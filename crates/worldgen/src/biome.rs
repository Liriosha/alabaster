use std::sync::OnceLock;

use crate::blending::Blender;
use crate::chunk::{ProtoChunk, SECTION_QUARTS};
use crate::climate::{LastResult, ParameterList, target};
use crate::context::SamplerContext;
use crate::definition::{BiomeDef, biome_defs};
use crate::random_state::RandomState;
use crate::retrogen::retrogen_biome;
use crate::volume::Volume;

const BIOME_REGISTRY: &str = "minecraft:worldgen/biome";
const QUART_SIZE: i32 = 4;
const END_CENTER_RADIUS_SQUARED: i64 = 4096;
const END_HIGHLANDS_ABOVE: f64 = 0.25;
const END_MIDLANDS_FROM: f64 = -0.0625;
const END_ISLANDS_BELOW: f64 = -0.21875;

pub type Biome = u16;

pub fn biome_names() -> &'static [&'static str] {
    static NAMES: OnceLock<&'static [&'static str]> = OnceLock::new();
    NAMES.get_or_init(|| {
        calcite_data::synchronized_registries()
            .iter()
            .find(|registry| registry.name == BIOME_REGISTRY)
            .map(|registry| registry.entries)
            .expect("the biome registry is synchronized")
    })
}

pub fn biome(name: &str) -> Biome {
    biome_names()
        .iter()
        .position(|entry| *entry == name)
        .unwrap_or_else(|| panic!("{name} is not a biome")) as Biome
}

pub fn biome_name(biome: Biome) -> &'static str {
    biome_names()[biome as usize]
}

pub fn biome_def(biome: Biome) -> &'static BiomeDef {
    &biome_defs()[usize::from(biome)]
}

pub struct EndBiomes {
    center: Biome,
    highlands: Biome,
    midlands: Biome,
    islands: Biome,
    barrens: Biome,
}

pub struct Checkerboard<'a> {
    pub biomes: &'a [Biome],
    pub shift: u32,
}

pub enum BiomeSource<'a> {
    MultiNoise(&'a ParameterList),
    TheEnd(EndBiomes),
    Fixed(Biome),
    Checkerboard(Checkerboard<'a>),
}

impl BiomeSource<'_> {
    pub fn the_end() -> BiomeSource<'static> {
        BiomeSource::TheEnd(EndBiomes {
            center: biome("minecraft:the_end"),
            highlands: biome("minecraft:end_highlands"),
            midlands: biome("minecraft:end_midlands"),
            islands: biome("minecraft:small_end_islands"),
            barrens: biome("minecraft:end_barrens"),
        })
    }

    pub fn possible_biomes(&self) -> Vec<Biome> {
        match self {
            BiomeSource::MultiNoise(list) => list.possible_biomes().to_vec(),
            BiomeSource::TheEnd(end) => end.all().to_vec(),
            BiomeSource::Fixed(biome) => vec![*biome],
            BiomeSource::Checkerboard(checkerboard) => {
                let mut distinct = Vec::new();
                for biome in checkerboard.biomes {
                    if !distinct.contains(biome) {
                        distinct.push(*biome);
                    }
                }
                distinct
            }
        }
    }

    pub fn create_biomes(
        &self,
        state: &RandomState,
        chunk: &mut ProtoChunk,
        last: &mut LastResult,
    ) {
        self.create_blended_biomes(state, None, chunk, last);
    }

    pub fn create_blended_biomes(
        &self,
        state: &RandomState,
        blender: Option<&Blender>,
        chunk: &mut ProtoChunk,
        last: &mut LastResult,
    ) {
        let mut ctx = SamplerContext::cached();
        let min_quart = [
            chunk.min_block_x() >> 2,
            chunk.min_y() >> 2,
            chunk.min_block_z() >> 2,
        ];
        match self {
            BiomeSource::MultiNoise(parameters) => {
                let volume = Volume::stepped(
                    [QUART_SIZE, chunk.height() >> 2, QUART_SIZE],
                    min_quart.map(|quart| quart << 2),
                    [QUART_SIZE; 3],
                );
                let climate = state.climate().map(|function| {
                    let mut buffer = vec![0.0; volume.len()];
                    state.sample_volume(&mut ctx, function, &mut buffer, &volume);
                    buffer
                });
                fill(chunk, min_quart, blender, |[x, y, z]| {
                    let index = volume.index(x - min_quart[0], y - min_quart[1], z - min_quart[2]);
                    parameters.find(
                        &target(climate.each_ref().map(|values| values[index])),
                        last,
                    )
                });
            }
            BiomeSource::TheEnd(biomes) => {
                fill(chunk, min_quart, blender, |quart| {
                    biomes.at(state, &mut ctx, quart)
                });
            }
            BiomeSource::Fixed(biome) => fill(chunk, min_quart, blender, |_| *biome),
            BiomeSource::Checkerboard(checkerboard) => {
                fill(chunk, min_quart, blender, |quart| checkerboard.at(quart))
            }
        }
    }

    pub fn noise_biome(
        &self,
        state: &RandomState,
        [x, y, z]: [i32; 3],
        last: &mut LastResult,
    ) -> Biome {
        let mut ctx = SamplerContext::uncached();
        match self {
            BiomeSource::MultiNoise(parameters) => {
                let climate = state
                    .climate()
                    .map(|function| state.sample(&mut ctx, function, x << 2, y << 2, z << 2));
                parameters.find(&target(climate), last)
            }
            BiomeSource::TheEnd(biomes) => biomes.at(state, &mut ctx, [x, y, z]),
            BiomeSource::Fixed(biome) => *biome,
            BiomeSource::Checkerboard(checkerboard) => checkerboard.at([x, y, z]),
        }
    }
}

impl Checkerboard<'_> {
    pub(crate) fn at(&self, [x, _, z]: [i32; 3]) -> Biome {
        let shift = self.shift & 31;
        let cell = (x >> shift).wrapping_add(z >> shift);
        self.biomes[cell.rem_euclid(self.biomes.len() as i32) as usize]
    }
}

impl EndBiomes {
    pub(crate) fn all(&self) -> [Biome; 5] {
        [
            self.center,
            self.highlands,
            self.midlands,
            self.islands,
            self.barrens,
        ]
    }

    pub(crate) fn at(
        &self,
        state: &RandomState,
        ctx: &mut SamplerContext,
        [x, y, z]: [i32; 3],
    ) -> Biome {
        let chunk_x = x.wrapping_shl(2) >> 4;
        let chunk_z = z.wrapping_shl(2) >> 4;
        if i64::from(chunk_x).pow(2) + i64::from(chunk_z).pow(2) <= END_CENTER_RADIUS_SQUARED {
            return self.center;
        }
        let weird_x = chunk_x.wrapping_mul(2).wrapping_add(1).wrapping_mul(8);
        let weird_z = chunk_z.wrapping_mul(2).wrapping_add(1).wrapping_mul(8);
        let height =
            f64::from(state.sample(ctx, state.climate()[3], weird_x, y.wrapping_shl(2), weird_z));
        if height > END_HIGHLANDS_ABOVE {
            self.highlands
        } else if height >= END_MIDLANDS_FROM {
            self.midlands
        } else if height < END_ISLANDS_BELOW {
            self.islands
        } else {
            self.barrens
        }
    }
}

fn fill(
    chunk: &mut ProtoChunk,
    min_quart: [i32; 3],
    blender: Option<&Blender>,
    mut resolve: impl FnMut([i32; 3]) -> Biome,
) {
    let first_section = chunk.min_y() >> 4;
    let mut filled = Vec::new();
    for section_y in chunk.generation_min_y() >> 4..=chunk.generation_max_y() >> 4 {
        let quart_min_y = section_y << 2;
        let mut biomes = Vec::with_capacity(64);
        for x in 0..SECTION_QUARTS {
            for y in 0..SECTION_QUARTS {
                for z in 0..SECTION_QUARTS {
                    let quart = [min_quart[0] + x, quart_min_y + y, min_quart[2] + z];
                    biomes.push(([x, y, z], decorated(chunk, blender, &mut resolve, quart)));
                }
            }
        }
        filled.push(((section_y - first_section) as usize, biomes));
    }
    for (section, biomes) in filled {
        for ([x, y, z], biome) in biomes {
            chunk.set_biome(section, x, y, z, biome);
        }
    }
}

fn decorated(
    chunk: &ProtoChunk,
    blender: Option<&Blender>,
    resolve: &mut impl FnMut([i32; 3]) -> Biome,
    quart: [i32; 3],
) -> Biome {
    let biome = blender
        .and_then(|blender| blender.biome(quart))
        .unwrap_or_else(|| resolve(quart));
    if chunk.is_upgrading() {
        retrogen_biome(chunk, quart, biome)
    } else {
        biome
    }
}
