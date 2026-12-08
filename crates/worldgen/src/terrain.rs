use std::collections::HashMap;

use calcite_data::BlockState;

use crate::aquifer::{Aquifer, FluidPicker};
use crate::biome::{Biome, BiomeSource};
use crate::biome_manager::{BiomeRegion, obfuscate_seed};
use crate::blending::{BlendOutput, Blender, CarvingFilter};
use crate::carver::{self, Carving};
use crate::chunk::{ChunkStatus, HeightmapKind, ProtoChunk};
use crate::climate::LastResult;
use crate::context::{ContextSampler, SamplerContext};
use crate::definition::SettingsDef;
use crate::providers::{Generation, GeneratorShape};
use crate::random_state::RandomState;
use crate::retrogen::finish_terrain;
use crate::volume::Volume;

pub struct NoiseGenerator {
    settings: &'static SettingsDef,
    pub(crate) default_block: BlockState,
    pub(crate) fluid_picker: FluidPicker,
}

pub struct NoiseChunk<'c> {
    state: &'c RandomState,
    volume: Volume,
    samplers: SamplerContext<'c>,
    aquifer: Aquifer,
}

impl Drop for NoiseChunk<'_> {
    fn drop(&mut self) {
        self.state
            .release_context(std::mem::take(&mut self.samplers));
    }
}

impl NoiseGenerator {
    pub fn new(settings: &'static SettingsDef) -> NoiseGenerator {
        NoiseGenerator {
            settings,
            default_block: settings.default_block,
            fluid_picker: FluidPicker::new(settings.sea_level, settings.default_fluid),
        }
    }

    pub fn settings(&self) -> &'static SettingsDef {
        self.settings
    }

    pub fn noise_chunk<'c>(
        &self,
        state: &'c RandomState,
        chunk: &ProtoChunk,
    ) -> Option<NoiseChunk<'c>> {
        self.noise_chunk_near_structures(state, chunk, None)
    }

    pub fn noise_chunk_near_structures<'c>(
        &self,
        state: &'c RandomState,
        chunk: &ProtoChunk,
        beardifier: Option<&'c dyn ContextSampler>,
    ) -> Option<NoiseChunk<'c>> {
        let volume = self.noise_volume(chunk)?;
        Some(self.noise_chunk_in(state, volume, beardifier, None))
    }

    pub fn noise_volume(&self, chunk: &ProtoChunk) -> Option<Volume> {
        let min_y = self.settings.min_y.max(chunk.generation_min_y());
        let height =
            (self.settings.min_y + self.settings.height).min(chunk.generation_max_y() + 1) - min_y;
        if height <= 0 {
            return None;
        }
        Some(Volume::blocks(
            [16, height, 16],
            [chunk.min_block_x(), min_y, chunk.min_block_z()],
        ))
    }

    fn noise_chunk_in<'c>(
        &self,
        state: &'c RandomState,
        volume: Volume,
        beardifier: Option<&'c dyn ContextSampler>,
        blending: Option<&'c BlendOutput<'c>>,
    ) -> NoiseChunk<'c> {
        let mut samplers = state.cached_context();
        if let Some(beardifier) = beardifier {
            samplers.set_beardifier(beardifier);
        }
        if let Some(blending) = blending {
            samplers.set_blending(blending.blender, &blending.alpha, &blending.offset);
        }
        let aquifer = Aquifer::new(state, &mut samplers, self.fluid_picker, &volume);
        NoiseChunk {
            state,
            volume,
            samplers,
            aquifer,
        }
    }

    pub fn build_terrain(
        &self,
        state: &RandomState,
        region: &BiomeRegion,
        source: &BiomeSource,
        last: &mut LastResult,
        carver_biomes: &mut CarverBiomes,
        chunk: &mut ProtoChunk,
    ) {
        self.build_terrain_near_structures(
            state,
            region,
            source,
            (last, carver_biomes),
            None,
            chunk,
        );
    }

    pub fn build_terrain_near_structures(
        &self,
        state: &RandomState,
        region: &BiomeRegion,
        source: &BiomeSource,
        caches: (&mut LastResult, &mut CarverBiomes),
        beardifier: Option<&dyn ContextSampler>,
        chunk: &mut ProtoChunk,
    ) {
        self.build_blended_terrain(state, (region, source), caches, (beardifier, None), chunk);
    }

    pub fn build_blended_terrain(
        &self,
        state: &RandomState,
        (region, source): (&BiomeRegion, &BiomeSource),
        (last, carver_biomes): (&mut LastResult, &mut CarverBiomes),
        (beardifier, blender): (Option<&dyn ContextSampler>, Option<&Blender>),
        chunk: &mut ProtoChunk,
    ) {
        if let Some(volume) = self.noise_volume(chunk) {
            let blending = blender.map(|blender| BlendOutput::new(blender, &volume));
            let mut noise = self.noise_chunk_in(state, volume, beardifier, blending.as_ref());
            self.fill_from_noise(state, &mut noise, chunk);
            self.build_surface(state, &mut noise, region, chunk);
            let filter = blender.and_then(Blender::carving_filter);
            self.carve_filtered(
                state,
                &mut noise,
                source,
                (last, carver_biomes),
                filter,
                chunk,
            );
        }
        finish_terrain(chunk);
        chunk.prime_heightmaps(&HeightmapKind::FINAL);
        chunk.set_status(ChunkStatus::Terrain);
    }

    pub fn shape(&self) -> GeneratorShape {
        GeneratorShape {
            min_y: self.settings.min_y,
            height: self.settings.height,
            sea_level: self.settings.sea_level,
            legacy_random_source: self.settings.legacy_random_source,
        }
    }

    pub(crate) fn generation(&self, chunk: &ProtoChunk) -> Generation {
        self.shape()
            .generation(chunk.generation_min_y(), chunk.generation_height())
    }

    pub fn fill_from_noise(
        &self,
        state: &RandomState,
        noise: &mut NoiseChunk,
        chunk: &mut ProtoChunk,
    ) {
        let NoiseChunk {
            volume,
            samplers,
            aquifer,
            ..
        } = noise;
        let mut density = samplers.take(volume.len());
        state.sample_volume(samplers, state.final_density(), &mut density, volume);
        for z in 0..volume.size_z {
            let block_z = volume.block_z(z);
            for x in 0..volume.size_x {
                let block_x = volume.block_x(x);
                for y in (0..volume.size_y).rev() {
                    let block_y = volume.block_y(y);
                    let value = f64::from(density[volume.index(x, y, z)]);
                    let block = aquifer
                        .compute_substance(state, samplers, [block_x, block_y, block_z], value)
                        .unwrap_or(self.default_block);
                    if block != BlockState::AIR {
                        chunk.set_block_state(x, block_y, z, block);
                        chunk.update_heightmap(HeightmapKind::OceanFloorWg, x, block_y, z, block);
                        chunk.update_heightmap(HeightmapKind::WorldSurfaceWg, x, block_y, z, block);
                        if aquifer.should_schedule_fluid_update() && block.has_fluid() {
                            chunk.mark_for_post_processing(block_x, block_y, block_z);
                        }
                    }
                }
            }
        }
        samplers.give(density);
    }

    pub fn build_surface(
        &self,
        state: &RandomState,
        noise: &mut NoiseChunk,
        region: &BiomeRegion,
        chunk: &mut ProtoChunk,
    ) {
        let generation = self.generation(chunk);
        state.materials().build_surface(
            state,
            &mut noise.samplers,
            &noise.volume,
            generation,
            region,
            chunk,
        );
    }

    pub fn carve(
        &self,
        state: &RandomState,
        noise: &mut NoiseChunk,
        source: &BiomeSource,
        last: &mut LastResult,
        chunk: &mut ProtoChunk,
    ) {
        self.carve_cached(
            state,
            noise,
            source,
            last,
            &mut CarverBiomes::default(),
            chunk,
        );
    }

    pub fn carve_cached(
        &self,
        state: &RandomState,
        noise: &mut NoiseChunk,
        source: &BiomeSource,
        last: &mut LastResult,
        carver_biomes: &mut CarverBiomes,
        chunk: &mut ProtoChunk,
    ) {
        self.carve_filtered(state, noise, source, (last, carver_biomes), None, chunk);
    }

    fn carve_filtered(
        &self,
        state: &RandomState,
        noise: &mut NoiseChunk,
        source: &BiomeSource,
        (last, carver_biomes): (&mut LastResult, &mut CarverBiomes),
        filter: Option<&CarvingFilter>,
        chunk: &mut ProtoChunk,
    ) {
        let generation = self.generation(chunk);
        let mut carver_biome = |quart: [i32; 3]| {
            *carver_biomes
                .0
                .entry([quart[0] >> 2, quart[2] >> 2])
                .or_insert_with(|| source.noise_biome(state, quart, last))
        };
        let protected = if chunk.is_upgrading() {
            0
        } else {
            carver::PROTECTED_BLOCKS_ON_TOP
        };
        let mask = carver::carve(
            state.seed(),
            (&generation, protected),
            &mut carver_biome,
            [chunk.x(), chunk.z()],
        );
        let mut noise_biome = |quart: [i32; 3]| source.noise_biome(state, quart, last);
        if mask.is_empty() {
            return;
        }
        let mut carving = Carving {
            state,
            generation,
            samplers: &mut noise.samplers,
            aquifer: &mut noise.aquifer,
            zoom_seed: obfuscate_seed(state.seed()),
        };
        carving.apply(&mask, filter, &mut noise_biome, chunk);
    }
}

#[derive(Default)]
pub struct CarverBiomes(HashMap<[i32; 2], Biome>);
