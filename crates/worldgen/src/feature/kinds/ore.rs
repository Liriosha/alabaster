use calcite_data::{BlockState, Direction};
use calcite_java::mth::{ceil, floor, sin as table_sin};
use calcite_java::round_float;
use calcite_random::RandomSource;

use crate::chunk::HeightmapKind;
use crate::feature::defs::{OreDef, Replacement};
use crate::feature::level::FeatureLevel;

const PI: f32 = std::f64::consts::PI as f32;

pub fn place<L: FeatureLevel>(
    def: &OreDef,
    region: &mut L,
    random: &mut L::Random,
    [x, y, z]: [i32; 3],
) -> bool {
    let direction = random.next_float() * PI;
    let spread = def.size as f32 / 8.0;
    let max_radius = ceil((def.size as f32 / 16.0 * 2.0 + 1.0) / 2.0);
    let sin = calcite_math::sin(f64::from(direction));
    let cos = calcite_math::cos(f64::from(direction));
    let ends = [
        f64::from(x) + sin * f64::from(spread),
        f64::from(x) - sin * f64::from(spread),
        f64::from(z) + cos * f64::from(spread),
        f64::from(z) - cos * f64::from(spread),
        f64::from(y + random.next_int_bounded(3) - 2),
        f64::from(y + random.next_int_bounded(3) - 2),
    ];
    let reach = ceil(spread);
    let start = [
        x - reach - max_radius,
        y - 2 - max_radius,
        z - reach - max_radius,
    ];
    let size_xz = 2 * (reach + max_radius);
    let size_y = 2 * (2 + max_radius);
    for probe_x in start[0]..=start[0] + size_xz {
        for probe_z in start[2]..=start[2] + size_xz {
            if start[1] <= region.height(HeightmapKind::OceanFloorWg, probe_x, probe_z) {
                return place_blob(def, region, random, ends, start, [size_xz, size_y]);
            }
        }
    }
    false
}

fn place_blob<L: FeatureLevel>(
    def: &OreDef,
    region: &mut L,
    random: &mut L::Random,
    [x0, x1, z0, z1, y0, y1]: [f64; 6],
    start: [i32; 3],
    [size_xz, size_y]: [i32; 2],
) -> bool {
    let size = def.size as usize;
    let mut spheres = vec![[0.0f64; 4]; size];
    for (index, sphere) in spheres.iter_mut().enumerate() {
        let step = index as f32 / def.size as f32;
        let lerp = |from: f64, to: f64| from + f64::from(step) * (to - from);
        let spread = random.next_double() * f64::from(def.size) / 16.0;
        let radius = (f64::from(table_sin(f64::from(PI * step)) + 1.0) * spread + 1.0) / 2.0;
        *sphere = [lerp(x0, x1), lerp(y0, y1), lerp(z0, z1), radius];
    }
    for first in 0..size.saturating_sub(1) {
        if spheres[first][3] <= 0.0 {
            continue;
        }
        for second in first + 1..size {
            if spheres[second][3] <= 0.0 {
                continue;
            }
            let dx = spheres[first][0] - spheres[second][0];
            let dy = spheres[first][1] - spheres[second][1];
            let dz = spheres[first][2] - spheres[second][2];
            let dr = spheres[first][3] - spheres[second][3];
            if dr * dr > dx * dx + dy * dy + dz * dz {
                if dr > 0.0 {
                    spheres[second][3] = -1.0;
                } else {
                    spheres[first][3] = -1.0;
                }
            }
        }
    }
    let mut tested: Vec<bool> = Vec::new();
    let mut placed = 0;
    for &[xx, yy, zz, radius] in &spheres {
        if radius < 0.0 {
            continue;
        }
        let x_min = floor(xx - radius).max(start[0]);
        let y_min = floor(yy - radius).max(start[1]);
        let z_min = floor(zz - radius).max(start[2]);
        let x_max = floor(xx + radius).max(x_min);
        let y_max = floor(yy + radius).max(y_min);
        let z_max = floor(zz + radius).max(z_min);
        for x in x_min..=x_max {
            let xd = (f64::from(x) + 0.5 - xx) / radius;
            if xd * xd >= 1.0 {
                continue;
            }
            for y in y_min..=y_max {
                let yd = (f64::from(y) + 0.5 - yy) / radius;
                if xd * xd + yd * yd >= 1.0 {
                    continue;
                }
                for z in z_min..=z_max {
                    let zd = (f64::from(z) + 0.5 - zz) / radius;
                    if xd * xd + yd * yd + zd * zd >= 1.0 || region.is_outside_build_height(y) {
                        continue;
                    }
                    let bit = (x - start[0]
                        + (y - start[1]) * size_xz
                        + (z - start[2]) * size_xz * size_y) as usize;
                    if tested.len() <= bit {
                        tested.resize(bit + 1, false);
                    }
                    if tested[bit] {
                        continue;
                    }
                    tested[bit] = true;
                    let position = [x, y, z];
                    if !region.ensure_can_write(position) {
                        continue;
                    }
                    let state = region.section_block(position);
                    for target in def.targets {
                        if can_place(
                            def,
                            state,
                            |at| region.section_block(at),
                            random,
                            target,
                            position,
                        ) {
                            region.set_section_block(position, target.state.get());
                            placed += 1;
                            break;
                        }
                    }
                }
            }
        }
    }
    placed > 0
}

pub fn place_scattered<L: FeatureLevel>(
    def: &OreDef,
    region: &mut L,
    random: &mut L::Random,
    origin: [i32; 3],
) -> bool {
    let tries = random.next_int_bounded(def.size + 1);
    for index in 0..tries {
        let reach = index.min(7);
        let mut offset = || round_float((random.next_float() - random.next_float()) * reach as f32);
        let dx = offset();
        let dy = offset();
        let dz = offset();
        let position = [origin[0] + dx, origin[1] + dy, origin[2] + dz];
        let state = region.block(position);
        for target in def.targets {
            if can_place(def, state, |at| region.block(at), random, target, position) {
                region.set_block(random, position, target.state.get(), 2);
                break;
            }
        }
    }
    true
}

fn can_place(
    def: &OreDef,
    state: BlockState,
    block: impl Fn([i32; 3]) -> BlockState,
    random: &mut impl RandomSource,
    target: &Replacement,
    position: [i32; 3],
) -> bool {
    if !target.target.test(state, position, random) {
        return false;
    }
    let skip_air_check = if def.discard_chance <= 0.0 {
        true
    } else if def.discard_chance >= 1.0 {
        false
    } else {
        random.next_float() >= def.discard_chance
    };
    skip_air_check
        || !Direction::ALL
            .iter()
            .any(|direction| block(direction.relative(position)).is_air())
}
