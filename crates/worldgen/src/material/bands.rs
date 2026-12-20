use calcite_data::BlockState;
use calcite_java::round_float;
use calcite_random::RandomSource;

use crate::material::state;
use crate::noise::NoiseStack;

pub const BAND_COUNT: usize = 192;

pub fn generate(random: &mut impl RandomSource) -> [BlockState; BAND_COUNT] {
    let mut bands = [state("minecraft:terracotta"); BAND_COUNT];
    let mut index = 0usize;
    while index < BAND_COUNT {
        index += random.next_int_bounded(5) as usize + 1;
        if index < BAND_COUNT {
            bands[index] = state("minecraft:orange_terracotta");
        }
        index += 1;
    }
    make_bands(random, &mut bands, 1, state("minecraft:yellow_terracotta"));
    make_bands(random, &mut bands, 2, state("minecraft:brown_terracotta"));
    make_bands(random, &mut bands, 1, state("minecraft:red_terracotta"));
    let white_bands = random.next_int_between_inclusive(9, 15);
    let white = state("minecraft:white_terracotta");
    let light_gray = state("minecraft:light_gray_terracotta");
    let mut placed = 0;
    let mut start = 0usize;
    while placed < white_bands && start < BAND_COUNT {
        bands[start] = white;
        if start > 1 && random.next_boolean() {
            bands[start - 1] = light_gray;
        }
        if start + 1 < BAND_COUNT && random.next_boolean() {
            bands[start + 1] = light_gray;
        }
        placed += 1;
        start += random.next_int_bounded(16) as usize + 4;
    }
    bands
}

fn make_bands(
    random: &mut impl RandomSource,
    bands: &mut [BlockState; BAND_COUNT],
    base_width: i32,
    band: BlockState,
) {
    let count = random.next_int_between_inclusive(6, 15);
    for _ in 0..count {
        let width = base_width + random.next_int_bounded(3);
        let start = random.next_int_bounded(BAND_COUNT as i32) as usize;
        let mut offset = 0;
        while start + offset < BAND_COUNT && (offset as i32) < width {
            bands[start + offset] = band;
            offset += 1;
        }
    }
}

pub fn band(
    bands: &[BlockState; BAND_COUNT],
    offset_noise: &NoiseStack,
    x: i32,
    y: i32,
    z: i32,
) -> BlockState {
    let offset = round_float(offset_noise.get(f64::from(x), 0.0, f64::from(z)) * 4.0);
    let length = BAND_COUNT as i32;
    bands[((y + offset + length) % length) as usize]
}
