use calcite_java::mth;
use calcite_random::{LegacyRandom, RandomSource};

use crate::brain::vec::{add, length, length_sqr, normalize, scale, subtract};
use crate::controls::Controlled;

use super::long_jump::JumperView;

const FINAL_SCALE: f64 = 0.95f32 as f64;
const CHECK_STEP: f64 = 0.9f32 as f64;
const HALF: f64 = 0.5;

pub fn java_shuffle<T>(list: &mut [T], random: &mut LegacyRandom) {
    for size in (2..=list.len()).rev() {
        let bound = i32::try_from(size).expect("shuffled lists are small");
        let other = random.next_int_bounded(bound) as usize;
        list.swap(size - 1, other);
    }
}

pub fn jump_vector_for_angle<C: JumperView>(
    mob: &C,
    target: [f64; 3],
    max_velocity: f32,
    angle: i32,
    check_collision: bool,
) -> Option<[f64; 3]> {
    let origin = mob.body().position();
    let plane = scale(
        normalize([target[0] - origin[0], 0.0, target[2] - origin[2]]),
        HALF,
    );
    let direction = subtract(subtract(target, plane), origin);
    let angrad = mth::deg_to_rad_float_pi(angle as f32);
    let xz_angle = calcite_math::atan2(direction[2], direction[0]);
    let r2 = length_sqr(subtract(direction, [0.0, direction[1], 0.0]));
    let r = r2.sqrt();
    let y = direction[1];
    let gravity = mob.gravity();
    let sin2ang = calcite_math::sin(f64::from(2.0 * angrad));
    let cosangsqr = calcite_math::pow(calcite_math::cos(f64::from(angrad)), 2.0);
    let sinangrad = calcite_math::sin(f64::from(angrad));
    let cosangrad = calcite_math::cos(f64::from(angrad));
    let sinxz = calcite_math::sin(xz_angle);
    let cosxz = calcite_math::cos(xz_angle);
    let v0sqr = r2 * gravity / (r * sin2ang - 2.0 * y * cosangsqr);
    if v0sqr < 0.0 {
        return None;
    }
    let v0 = v0sqr.sqrt();
    if v0 > f64::from(max_velocity) {
        return None;
    }
    let v0r = v0 * cosangrad;
    let v0y = v0 * sinangrad;
    if check_collision {
        let samples = mth::ceil_double(r / v0r).wrapping_mul(2);
        let mut ri = 0.0;
        let mut previous: Option<[f64; 3]> = None;
        for _ in 0..samples - 1 {
            ri += r / f64::from(samples);
            let yi = sinangrad / cosangrad * ri
                - calcite_math::pow(ri, 2.0) * gravity
                    / (2.0 * v0sqr * calcite_math::pow(cosangrad, 2.0));
            let sample = [
                origin[0] + ri * cosxz,
                origin[1] + yi,
                origin[2] + ri * sinxz,
            ];
            if let Some(previous) = previous
                && !clear_transition(mob, previous, sample)
            {
                return None;
            }
            previous = Some(sample);
        }
    }
    Some(scale([v0r * cosxz, v0y, v0r * sinxz], FINAL_SCALE))
}

fn clear_transition<C: JumperView>(mob: &C, from: [f64; 3], to: [f64; 3]) -> bool {
    let [width, height] = mob.long_jumping_size();
    let direction = subtract(to, from);
    let min_dimension = f64::from(width.min(height));
    let checks = mth::ceil_double(length(direction) / min_dimension);
    let normalized = normalize(direction);
    let mut next = from;
    for index in 0..checks {
        next = if index == checks - 1 {
            to
        } else {
            add(next, scale(normalized, min_dimension * CHECK_STEP))
        };
        if !mob.no_collision(jumping_box(next, width, height)) {
            return false;
        }
    }
    true
}

fn jumping_box([x, y, z]: [f64; 3], width: f32, height: f32) -> [f64; 6] {
    let half = f64::from(width / 2.0);
    let height = f64::from(height);
    [x - half, y, z - half, x + half, y + height, z + half]
}
