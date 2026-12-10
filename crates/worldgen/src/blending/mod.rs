mod blender;
mod border;
mod carving;
mod column;
mod data;
mod output;
mod packed;

use std::sync::OnceLock;

use calcite_random::XoroshiroRandom;

use crate::definition::{NoiseDef, Normalization};
use crate::noise::{NoiseStack, NormalNoise, parity_amplitude};

pub use blender::Blender;
pub use border::generate_border_ticks;
pub use carving::CarvingFilter;
pub use column::OldChunk;
pub use data::{BlendingData, CELL_COLUMN_COUNT, OldArea, Packed};
pub use output::BlendOutput;

pub const NORTH: u8 = 1;
pub const NORTH_EAST: u8 = 2;
pub const EAST: u8 = 4;
pub const SOUTH_EAST: u8 = 8;
pub const SOUTH: u8 = 16;
pub const SOUTH_WEST: u8 = 32;
pub const WEST: u8 = 64;
pub const NORTH_WEST: u8 = 128;
pub const DIRECTION8: [(u8, [i32; 2]); 8] = [
    (NORTH, [0, -1]),
    (NORTH_EAST, [1, -1]),
    (EAST, [1, 0]),
    (SOUTH_EAST, [1, 1]),
    (SOUTH, [0, 1]),
    (SOUTH_WEST, [-1, 1]),
    (WEST, [-1, 0]),
    (NORTH_WEST, [-1, -1]),
];
pub const HEIGHT_RANGE_CHUNKS: i32 = 7;
const SHIFT_SEED: i64 = 42;
const SHIFT_FIRST_OCTAVE: i32 = -3;
const SHIFT_AMPLITUDES: [f64; 4] = [1.0, 1.0, 1.0, 0.0];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sides(pub u8);

impl Sides {
    pub fn of(mut matches: impl FnMut([i32; 2]) -> bool) -> Sides {
        Sides(
            DIRECTION8
                .iter()
                .filter(|(_, step)| matches(*step))
                .fold(0, |sides, (side, _)| sides | side),
        )
    }

    pub fn has(self, side: u8) -> bool {
        self.0 & side != 0
    }

    pub fn any(self, sides: u8) -> bool {
        self.0 & sides != 0
    }
}

fn shift_noise() -> &'static NoiseStack {
    static DEF: OnceLock<NoiseDef> = OnceLock::new();
    static NOISE: OnceLock<NoiseStack> = OnceLock::new();
    NOISE.get_or_init(|| {
        let def = DEF.get_or_init(|| NoiseDef {
            name: "minecraft:offset",
            first_octave: SHIFT_FIRST_OCTAVE,
            base_amplitude: parity_amplitude(
                SHIFT_FIRST_OCTAVE,
                SHIFT_AMPLITUDES.len() as i32,
                &SHIFT_AMPLITUDES,
            ),
            octave_count: SHIFT_AMPLITUDES.len() as i32,
            normalize: Normalization::Enabled,
            amplitudes: &SHIFT_AMPLITUDES,
        });
        NormalNoise::new(def).create(&mut XoroshiroRandom::new(SHIFT_SEED))
    })
}
