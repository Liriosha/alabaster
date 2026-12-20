use calcite_java::mth::{cos, sin};
use calcite_random::{LegacyRandom, RandomSource};

use crate::carver::mask::{CarvingMask, can_reach, carve_ellipsoid};
use crate::definition::CaveDef;
use crate::providers::Generation;

const RANGE: i32 = 4;
const TAU: f32 = std::f64::consts::TAU as f32;
const HALF_PI: f32 = std::f64::consts::FRAC_PI_2 as f32;
const PI: f32 = std::f64::consts::PI as f32;

struct Tunnel {
    horizontal_multiplier: f64,
    vertical_multiplier: f64,
    floor_level: f64,
}

pub fn carve(
    def: &CaveDef,
    generation: &Generation,
    random: &mut LegacyRandom,
    chunk: [i32; 2],
    source: [i32; 2],
    mask: &mut CarvingMask,
) {
    let max_distance = (RANGE * 2 - 1) << 4;
    let caves = def.count.sample(random);
    for _ in 0..caves {
        let x = f64::from((source[0] << 4) + random.next_int_bounded(16));
        let y = f64::from(def.y.sample(random, generation));
        let z = f64::from((source[1] << 4) + random.next_int_bounded(16));
        let horizontal_multiplier = f64::from(def.horizontal_radius_multiplier.sample(random));
        let vertical_multiplier = f64::from(def.vertical_radius_multiplier.sample(random));
        let start_vertical = f64::from(def.start_vertical_radius_multiplier.sample(random));
        let floor_level = f64::from(def.floor_level.sample(random));
        let tunnel = Tunnel {
            horizontal_multiplier,
            vertical_multiplier,
            floor_level,
        };
        let mut tunnels = 1;
        if random.next_int_bounded(4) == 0 {
            let y_scale = f64::from(def.room_vertical_radius_multiplier.sample(random));
            let thickness = 1.0 + random.next_float() * 6.0;
            let horizontal_radius = 1.5 + f64::from(sin(f64::from(HALF_PI)) * thickness);
            let skip = |xd, yd, zd, _| skips(xd, yd, zd, tunnel.floor_level);
            carve_ellipsoid(
                chunk,
                [x + 1.0, y, z],
                horizontal_radius,
                horizontal_radius * y_scale,
                mask,
                skip,
            );
            tunnels += random.next_int_bounded(4);
        }
        for _ in 0..tunnels {
            let horizontal_rotation = random.next_float() * TAU;
            let vertical_rotation = (random.next_float() - 0.5) / 4.0;
            let thickness = thickness(def, random);
            let distance = max_distance - random.next_int_bounded(max_distance / 4);
            let seed = random.next_long();
            let rotation = [horizontal_rotation, vertical_rotation];
            create_tunnel(
                &tunnel,
                chunk,
                seed,
                [x, y, z],
                thickness,
                rotation,
                [0, distance],
                start_vertical,
                mask,
            );
        }
    }
}

fn thickness(def: &CaveDef, random: &mut LegacyRandom) -> f32 {
    let mut thickness = def.thickness.sample(random);
    if def.weird_thickness_bias && random.next_int_bounded(10) == 0 {
        thickness *= random.next_float() * random.next_float() * 3.0 + 1.0;
    }
    thickness
}

fn skips(xd: f64, yd: f64, zd: f64, floor_level: f64) -> bool {
    yd <= floor_level || xd * xd + yd * yd + zd * zd >= 1.0
}

#[allow(clippy::too_many_arguments)]
fn create_tunnel(
    tunnel: &Tunnel,
    chunk: [i32; 2],
    seed: i64,
    [mut x, mut y, mut z]: [f64; 3],
    thickness: f32,
    [mut horizontal_rotation, mut vertical_rotation]: [f32; 2],
    [step, distance]: [i32; 2],
    y_scale: f64,
    mask: &mut CarvingMask,
) {
    let mut random = LegacyRandom::new(seed);
    let split = random.next_int_bounded(distance / 2) + distance / 4;
    let steep = random.next_int_bounded(6) == 0;
    let mut y_rotation_speed = 0.0f32;
    let mut x_rotation_speed = 0.0f32;
    for current in step..distance {
        let horizontal_radius =
            1.5 + f64::from(sin(f64::from(PI * current as f32 / distance as f32)) * thickness);
        let vertical_radius = horizontal_radius * y_scale;
        let cos_x = cos(f64::from(vertical_rotation));
        x += f64::from(cos(f64::from(horizontal_rotation)) * cos_x);
        y += f64::from(sin(f64::from(vertical_rotation)));
        z += f64::from(sin(f64::from(horizontal_rotation)) * cos_x);
        vertical_rotation *= if steep { 0.92 } else { 0.7 };
        vertical_rotation += x_rotation_speed * 0.1;
        horizontal_rotation += y_rotation_speed * 0.1;
        x_rotation_speed *= 0.9;
        y_rotation_speed *= 0.75;
        x_rotation_speed += (random.next_float() - random.next_float()) * random.next_float() * 2.0;
        y_rotation_speed += (random.next_float() - random.next_float()) * random.next_float() * 4.0;
        if current == split && thickness > 1.0 {
            for side in [-HALF_PI, HALF_PI] {
                let seed = random.next_long();
                let branch_thickness = random.next_float() * 0.5 + 0.5;
                let rotation = [horizontal_rotation + side, vertical_rotation / 3.0];
                create_tunnel(
                    tunnel,
                    chunk,
                    seed,
                    [x, y, z],
                    branch_thickness,
                    rotation,
                    [current, distance],
                    1.0,
                    mask,
                );
            }
            return;
        }
        if random.next_int_bounded(4) != 0 {
            if !can_reach(chunk, x, z, current, distance, thickness) {
                return;
            }
            let skip = |xd, yd, zd, _| skips(xd, yd, zd, tunnel.floor_level);
            carve_ellipsoid(
                chunk,
                [x, y, z],
                horizontal_radius * tunnel.horizontal_multiplier,
                vertical_radius * tunnel.vertical_multiplier,
                mask,
                skip,
            );
        }
    }
}
