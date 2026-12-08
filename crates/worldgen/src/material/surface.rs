use std::sync::OnceLock;

use calcite_data::{Block, BlockState};
use calcite_random::{PositionalRandomFactory, RandomSource};

use crate::biome::{Biome, biome};
use crate::biome_manager::BiomeRegion;
use crate::chunk::{HeightmapKind, ProtoChunk};
use crate::context::SamplerContext;
use crate::material::context::{Biomes, Context};
use crate::material::{MaterialSystem, state};
use crate::mth::{floor, min_f64};
use crate::providers::Generation;
use crate::random_state::RandomState;
use crate::temperature::melts_iceberg_slightly;
use crate::volume::Volume;

const WAY_BELOW_MIN_Y: i32 = -2032 << 4;
const BADLANDS_PILLAR_BASE: f64 = 64.0;

struct Known {
    eroded_badlands: Biome,
    frozen_ocean: Biome,
    deep_frozen_ocean: Biome,
    water: Block,
    snow_block: BlockState,
    packed_ice: BlockState,
}

fn known() -> &'static Known {
    static KNOWN: OnceLock<Known> = OnceLock::new();
    KNOWN.get_or_init(|| Known {
        eroded_badlands: biome("minecraft:eroded_badlands"),
        frozen_ocean: biome("minecraft:frozen_ocean"),
        deep_frozen_ocean: biome("minecraft:deep_frozen_ocean"),
        water: state("minecraft:water").block(),
        snow_block: state("minecraft:snow_block"),
        packed_ice: state("minecraft:packed_ice"),
    })
}

struct Column<'a> {
    chunk: &'a mut ProtoChunk,
    x: i32,
    z: i32,
}

impl Column<'_> {
    fn get(&self, y: i32) -> BlockState {
        self.chunk.block_state(self.x, y, self.z)
    }

    fn set(&mut self, y: i32, state: BlockState) {
        if y >= self.chunk.generation_min_y() && y <= self.chunk.generation_max_y() {
            self.chunk.set_block(self.x, y, self.z, state);
            if state.has_fluid() {
                self.chunk.mark_for_post_processing(self.x, y, self.z);
            }
        }
    }
}

fn is_stone(state: BlockState) -> bool {
    !state.is_air() && !state.has_fluid()
}

fn gradient_x(chunk: &ProtoChunk, x: i32, z: i32) -> i32 {
    chunk.height_at(HeightmapKind::WorldSurfaceWg, (x + 1).min(15), z)
        - chunk.height_at(HeightmapKind::WorldSurfaceWg, (x - 1).max(0), z)
}

fn gradient_z(chunk: &ProtoChunk, x: i32, z: i32) -> i32 {
    chunk.height_at(HeightmapKind::WorldSurfaceWg, x, (z + 1).min(15))
        - chunk.height_at(HeightmapKind::WorldSurfaceWg, x, (z - 1).max(0))
}

impl MaterialSystem {
    #[allow(clippy::too_many_arguments)]
    pub fn build_surface(
        &self,
        state: &RandomState,
        samplers: &mut SamplerContext,
        noise_volume: &Volume,
        generation: Generation,
        region: &BiomeRegion,
        chunk: &mut ProtoChunk,
    ) {
        let known = known();
        let max_block_y = match chunk.highest_filled_section() {
            Some(section) => chunk.section_y(section) * 16 + 15,
            None => ((chunk.min_y() >> 4) - 1) * 16 + 15,
        };
        let expected = Volume::blocks(
            [
                noise_volume.size_x,
                (max_block_y - noise_volume.min_y + 1).max(1),
                noise_volume.size_z,
            ],
            [noise_volume.min_x, noise_volume.min_y, noise_volume.min_z],
        );
        let mut context = Context::new(
            self,
            state,
            samplers,
            Biomes::Region(region),
            generation,
            expected,
        );
        let (min_y, max_y) = (chunk.generation_min_y(), chunk.generation_max_y());
        for x in 0..16 {
            for z in 0..16 {
                let block_x = chunk.min_block_x() + x;
                let block_z = chunk.min_block_z() + z;
                let starting_height = chunk.height_at(HeightmapKind::WorldSurfaceWg, x, z) + 1;
                let surface_biome = region.biome(block_x, starting_height, block_z);
                let mut column = Column {
                    chunk: &mut *chunk,
                    x: block_x,
                    z: block_z,
                };
                if surface_biome == known.eroded_badlands {
                    self.eroded_badlands(&mut column, block_x, block_z, starting_height);
                }
                let height = column.chunk.height_at(HeightmapKind::WorldSurfaceWg, x, z) + 1;
                let gradients = [
                    gradient_x(column.chunk, x, z),
                    gradient_z(column.chunk, x, z),
                ];
                context.update_xz(block_x, block_z, gradients[0], gradients[1]);
                let mut stone_above = 0;
                let mut water_height = i32::MIN;
                let mut next_ceiling = i32::MAX;
                let end_y = min_y;
                for y in (end_y..=height).rev() {
                    let old = column.get(y);
                    if old.is_air() {
                        stone_above = 0;
                        water_height = i32::MIN;
                    } else if old.has_fluid() {
                        if water_height == i32::MIN {
                            water_height = y + 1;
                        }
                    } else {
                        if next_ceiling >= y {
                            next_ceiling = WAY_BELOW_MIN_Y;
                            for below in (end_y - 1..y).rev() {
                                if !is_stone(column.get(below)) {
                                    next_ceiling = below + 1;
                                    break;
                                }
                            }
                        }
                        stone_above += 1;
                        context.update_y(stone_above, y - next_ceiling + 1, water_height, y);
                        if y >= min_y
                            && y <= max_y
                            && let Some(state) = context.apply(self.root)
                        {
                            column.set(y, state);
                        }
                    }
                }
                if surface_biome == known.frozen_ocean || surface_biome == known.deep_frozen_ocean {
                    let min_surface = context.min_surface_level();
                    self.frozen_ocean(&mut column, min_surface, surface_biome, starting_height);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn top_material<'r>(
        &'r self,
        state: &'r RandomState,
        samplers: &'r mut SamplerContext,
        biomes: Biomes<'r>,
        generation: Generation,
        chunk: &ProtoChunk,
        [x, y, z]: [i32; 3],
        under_fluid: bool,
    ) -> Option<BlockState> {
        let expected = Volume::blocks([1, 1, 1], [x, y, z]);
        let mut context = Context::new(self, state, samplers, biomes, generation, expected);
        let gradients = [
            gradient_x(chunk, x & 15, z & 15),
            gradient_z(chunk, x & 15, z & 15),
        ];
        context.update_xz(x, z, gradients[0], gradients[1]);
        context.update_y(1, 1, if under_fluid { y + 1 } else { i32::MIN }, y);
        context.apply(self.root)
    }

    fn eroded_badlands(&self, column: &mut Column, block_x: i32, block_z: i32, height: i32) {
        let noises = &self.extensions;
        let (x, z) = (f64::from(block_x), f64::from(block_z));
        let surface = (f64::from(noises.badlands_surface.get(x, 0.0, z)) * 8.25).abs();
        let pillar = f64::from(noises.badlands_pillar.get(x * 0.2, 0.0, z * 0.2) * 15.0);
        let buffer = min_f64(surface, pillar);
        if buffer <= 0.0 {
            return;
        }
        let floor_height =
            (f64::from(noises.badlands_pillar_roof.get(x * 0.75, 0.0, z * 0.75)) * 1.5).abs();
        let top = BADLANDS_PILLAR_BASE
            + min_f64(buffer * buffer * 2.5, (floor_height * 50.0).ceil() + 24.0);
        let start_y = floor(top);
        if height > start_y {
            return;
        }
        let min_y = column.chunk.min_y();
        for y in (min_y..=start_y).rev() {
            let old = column.get(y);
            if old.block() == self.default_block.block() {
                break;
            }
            if old.block() == known().water {
                return;
            }
        }
        let mut y = start_y;
        while y >= min_y && column.get(y).is_air() {
            column.set(y, self.default_block);
            y -= 1;
        }
    }

    fn frozen_ocean(
        &self,
        column: &mut Column,
        min_surface: i32,
        surface_biome: Biome,
        height: i32,
    ) {
        let known = known();
        let noises = &self.extensions;
        let (block_x, block_z) = (column.x, column.z);
        let (x, z) = (f64::from(block_x), f64::from(block_z));
        let surface = (f64::from(noises.iceberg_surface.get(x, 0.0, z)) * 8.25).abs();
        let pillar = f64::from(noises.iceberg_pillar.get(x * 1.28, 0.0, z * 1.28) * 15.0);
        let iceberg = min_f64(surface, pillar);
        if iceberg <= 1.8 {
            return;
        }
        let roof = (f64::from(noises.iceberg_pillar_roof.get(x * 1.17, 0.0, z * 1.17)) * 1.5).abs();
        let mut top = min_f64(iceberg * iceberg * 1.2, (roof * 40.0).ceil() + 14.0);
        let sea_level = self.sea_level;
        if melts_iceberg_slightly(surface_biome, [block_x, sea_level, block_z], sea_level) {
            top -= 2.0;
        }
        if top <= 2.0 {
            return;
        }
        let bottom = f64::from(sea_level) - top - 7.0;
        top += f64::from(sea_level);
        let (top, bottom) = (top as i32, bottom as i32);
        let mut random = self.noise_random.at(block_x, 0, block_z);
        let max_snow_depth = 2 + random.next_int_bounded(4);
        let min_snow_height = sea_level + 18 + random.next_int_bounded(10);
        let mut snow_depth = 0;
        for y in (min_surface..=height.max(top + 1)).rev() {
            let old = column.get(y);
            let replace = (old.is_air() && y < top && random.next_double() > 0.01)
                || (old.block() == known.water
                    && y > bottom
                    && y < sea_level
                    && random.next_double() > 0.15);
            if replace {
                if snow_depth <= max_snow_depth && y > min_snow_height {
                    column.set(y, known.snow_block);
                    snow_depth += 1;
                } else {
                    column.set(y, known.packed_ice);
                }
            }
        }
    }
}
