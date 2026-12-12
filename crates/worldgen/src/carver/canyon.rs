use calcite_java::mth::{cos, sin};
use calcite_random::{LegacyRandom, RandomSource};

use crate::carver::mask::{CarvingMask, can_reach, carve_ellipsoid};
use crate::definition::CanyonDef;
use crate::providers::Generation;

const RANGE: i32 = 4;
const TAU: f32 = std::f64::consts::TAU as f32;
const PI: f32 = std::f64::consts::PI as f32;

pub fn carve(
    def: &CanyonDef,
    generation: &Generation,
    random: &mut LegacyRandom,
    chunk: [i32; 2],
    source: [i32; 2],
    mask: &mut CarvingMask,
) {
    let max_distance = (RANGE * 2 - 1) * 16;
    let x = f64::from((source[0] << 4) + random.next_int_bounded(16));
    let y = def.y.sample(random, generation);
    let z = f64::from((source[1] << 4) + random.next_int_bounded(16));
    let horizontal_rotation = random.next_float() * TAU;
    let vertical_rotation = def.vertical_rotation.sample(random);
    let y_scale = f64::from(def.y_scale.sample(random));
    let thickness = def.thickness.sample(random);
    let distance = (max_distance as f32 * def.distance_factor.sample(random)) as i32;
    let seed = random.next_long();
    let start = [x, f64::from(y), z];
    carve_canyon(
        def,
        generation,
        chunk,
        seed,
        start,
        thickness,
        [horizontal_rotation, vertical_rotation],
        distance,
        y_scale,
        mask,
    );
}

#[allow(clippy::too_many_arguments)]
fn carve_canyon(
    def: &CanyonDef,
    generation: &Generation,
    chunk: [i32; 2],
    seed: i64,
    [mut x, mut y, mut z]: [f64; 3],
    thickness: f32,
    [mut horizontal_rotation, mut vertical_rotation]: [f32; 2],
    distance: i32,
    y_scale: f64,
    mask: &mut CarvingMask,
) {
    let mut random = LegacyRandom::new(seed);
    let widths = width_factors(def, generation, &mut random);
    let mut y_rotation_speed = 0.0f32;
    let mut x_rotation_speed = 0.0f32;
    for current in 0..distance {
        let mut horizontal_radius =
            1.5 + f64::from(sin(f64::from(current as f32 * PI / distance as f32)) * thickness);
        let vertical_radius = horizontal_radius * y_scale;
        horizontal_radius *= f64::from(def.horizontal_radius_factor.sample(&mut random));
        let vertical_radius = scaled_vertical_radius(
            def,
            &mut random,
            vertical_radius,
            distance as f32,
            current as f32,
        );
        let cos_x = cos(f64::from(vertical_rotation));
        let sin_x = sin(f64::from(vertical_rotation));
        x += f64::from(cos(f64::from(horizontal_rotation)) * cos_x);
        y += f64::from(sin_x);
        z += f64::from(sin(f64::from(horizontal_rotation)) * cos_x);
        vertical_rotation *= 0.7;
        vertical_rotation += x_rotation_speed * 0.05;
        horizontal_rotation += y_rotation_speed * 0.05;
        x_rotation_speed *= 0.8;
        y_rotation_speed *= 0.5;
        x_rotation_speed += (random.next_float() - random.next_float()) * random.next_float() * 2.0;
        y_rotation_speed += (random.next_float() - random.next_float()) * random.next_float() * 4.0;
        if random.next_int_bounded(4) != 0 {
            if !can_reach(chunk, x, z, current, distance, thickness) {
                return;
            }
            let skip = |xd: f64, yd: f64, zd: f64, world_y: i32| {
                let index = (world_y - generation.min_y) as usize;
                (xd * xd + zd * zd) * f64::from(widths[index - 1]) + yd * yd / 6.0 >= 1.0
            };
            carve_ellipsoid(
                chunk,
                [x, y, z],
                horizontal_radius,
                vertical_radius,
                mask,
                skip,
            );
        }
    }
}

fn width_factors(def: &CanyonDef, generation: &Generation, random: &mut LegacyRandom) -> Vec<f32> {
    let mut factor = 1.0f32;
    (0..generation.depth)
        .map(|index| {
            if index == 0 || random.next_int_bounded(def.width_smoothness) == 0 {
                factor = 1.0 + random.next_float() * random.next_float();
            }
            factor * factor
        })
        .collect()
}

fn scaled_vertical_radius(
    def: &CanyonDef,
    random: &mut LegacyRandom,
    radius: f64,
    distance: f32,
    current: f32,
) -> f64 {
    let multiplier = 1.0 - (0.5 - current / distance).abs() * 2.0;
    let factor =
        def.vertical_radius_default_factor + def.vertical_radius_center_factor * multiplier;
    f64::from(factor) * radius * f64::from(random.next_float() * (1.0 - 0.75) + 0.75)
}
