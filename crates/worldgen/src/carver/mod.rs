mod canyon;
mod cave;
mod mask;

use std::sync::OnceLock;

use calcite_data::{Block, BlockState, TagSet};
use calcite_random::{LegacyRandom, RandomSource};

use crate::aquifer::Aquifer;
use crate::biome::{Biome, biome_def};
use crate::blending::CarvingFilter;
use crate::chunk::ProtoChunk;
use crate::context::SamplerContext;
use crate::definition::{BiomeCarvers, CarverDef, carvers};
use crate::material::{Biomes, state as block_state};
use crate::providers::Generation;
use crate::random_state::RandomState;
use crate::tags::BlockTag;

pub use mask::CarvingMask;

const RANGE: i32 = 8;
pub(crate) const PROTECTED_BLOCKS_ON_TOP: i32 = 7;
const UNCARVABLE: &str = "minecraft:uncarvable";
const CARVER_REGISTRY: &str = "minecraft:worldgen/carver";

struct Known {
    uncarvable: BlockTag,
    grass_block: Block,
    mycelium: Block,
    dirt: Block,
}

fn known() -> &'static Known {
    static KNOWN: OnceLock<Known> = OnceLock::new();
    KNOWN.get_or_init(|| Known {
        uncarvable: BlockTag::load(UNCARVABLE),
        grass_block: block_state("minecraft:grass_block").block(),
        mycelium: block_state("minecraft:mycelium").block(),
        dirt: block_state("minecraft:dirt").block(),
    })
}

fn biome_carvers<'t>(carvers: &BiomeCarvers, tags: &'t TagSet) -> impl Iterator<Item = u16> + 't {
    let (listed, tagged): (&'static [u16], &'t [u32]) = match carvers {
        BiomeCarvers::Listed(ids) => (ids, &[]),
        BiomeCarvers::Tagged(tag) => (&[], tags.get(CARVER_REGISTRY, tag).unwrap_or(&[])),
    };
    listed
        .iter()
        .copied()
        .chain(tagged.iter().map(|&id| id as u16))
}

pub fn carve(
    seed: i64,
    (generation, protected): (&Generation, i32),
    carver_biome: &mut dyn FnMut([i32; 3]) -> Biome,
    chunk: [i32; 2],
) -> CarvingMask {
    let max_y = generation.min_y + generation.depth - 1 - protected;
    let mut mask = CarvingMask::new(generation.min_y + 1, max_y);
    let mut random = LegacyRandom::new(0);
    let tags = calcite_data::tags();
    for dx in -RANGE..=RANGE {
        for dz in -RANGE..=RANGE {
            let source = [chunk[0] + dx, chunk[1] + dz];
            let biome = carver_biome([source[0] << 2, 0, source[1] << 2]);
            for (index, carver) in biome_carvers(&biome_def(biome).carvers, &tags).enumerate() {
                set_large_feature_seed(&mut random, seed.wrapping_add(index as i64), source);
                match &carvers()[usize::from(carver)] {
                    CarverDef::Cave(def) => {
                        if random.next_float() <= def.probability {
                            cave::carve(def, generation, &mut random, chunk, source, &mut mask);
                        }
                    }
                    CarverDef::Canyon(def) => {
                        if random.next_float() <= def.probability {
                            canyon::carve(def, generation, &mut random, chunk, source, &mut mask);
                        }
                    }
                }
            }
        }
    }
    mask
}

fn set_large_feature_seed(random: &mut LegacyRandom, seed: i64, [x, z]: [i32; 2]) {
    random.set_wrapped_seed(seed);
    let x_scale = random.next_long();
    let z_scale = random.next_long();
    random.set_wrapped_seed(
        i64::from(x).wrapping_mul(x_scale) ^ i64::from(z).wrapping_mul(z_scale) ^ seed,
    );
}

pub struct Carving<'a, 'c> {
    pub state: &'a RandomState,
    pub generation: Generation,
    pub samplers: &'a mut SamplerContext<'c>,
    pub aquifer: &'a mut Aquifer,
    pub zoom_seed: i64,
}

impl Carving<'_, '_> {
    pub fn apply(
        &mut self,
        mask: &CarvingMask,
        filter: Option<&CarvingFilter>,
        noise_biome: &mut dyn FnMut([i32; 3]) -> Biome,
        chunk: &mut ProtoChunk,
    ) {
        let known = known();
        let [min_x, min_z] = [chunk.min_block_x(), chunk.min_block_z()];
        mask.visit(|x, z, bottom, top| {
            let mut has_grass = false;
            let (world_x, world_z) = (min_x + x, min_z + z);
            for world_y in (bottom..=top).rev() {
                if filter.is_some_and(|filter| !filter.test(x, world_y, z)) {
                    continue;
                }
                let old = chunk.block_state(world_x, world_y, world_z);
                if known.uncarvable.contains(old.block()) {
                    continue;
                }
                if old.block() == known.grass_block || old.block() == known.mycelium {
                    has_grass = true;
                }
                let position = [world_x, world_y, world_z];
                let Some(state) =
                    self.aquifer
                        .compute_substance(self.state, self.samplers, position, 0.0)
                else {
                    continue;
                };
                chunk.set_block(world_x, world_y, world_z, state);
                if self.aquifer.should_schedule_fluid_update() && state.has_fluid() {
                    chunk.mark_for_post_processing(world_x, world_y, world_z);
                }
                if has_grass
                    && chunk.block_state(world_x, world_y - 1, world_z).block() == known.dirt
                {
                    self.replace_dirt(noise_biome, chunk, [world_x, world_y - 1, world_z], state);
                }
            }
        });
    }

    fn replace_dirt(
        &mut self,
        noise_biome: &mut dyn FnMut([i32; 3]) -> Biome,
        chunk: &mut ProtoChunk,
        [x, y, z]: [i32; 3],
        carved: BlockState,
    ) {
        let biomes = Biomes::Zoomed {
            seed: self.zoom_seed,
            resolver: noise_biome,
        };
        let system = self.state.materials();
        let top = system.top_material(
            self.state,
            self.samplers,
            biomes,
            self.generation,
            chunk,
            [x, y, z],
            carved.has_fluid(),
        );
        if let Some(top) = top {
            chunk.set_block(x, y, z, top);
            if top.has_fluid() {
                chunk.mark_for_post_processing(x, y, z);
            }
        }
    }
}
