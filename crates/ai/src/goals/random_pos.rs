use calcite_java::mth::atan2;
use calcite_random::RandomSource;

use crate::controls::Controlled;
use crate::mob::MobView;

const ATTEMPTS: usize = 10;
const CENTER: f64 = 0.5;
const RIGHT_ANGLE: f64 = std::f32::consts::FRAC_PI_2 as f64;
const AWAY_SPREAD: f64 = RIGHT_ANGLE;
const SQRT_OF_TWO: f64 = std::f32::consts::SQRT_2 as f64;

pub fn default_random_pos<C: MobView>(
    mob: &mut C,
    horizontal: i32,
    vertical: i32,
) -> Option<[f64; 3]> {
    let restrict = restricted_mob(mob, f64::from(horizontal));
    generate(mob, |mob| {
        let direction = random_direction(mob, horizontal, vertical);
        let block = toward_direction(mob, f64::from(horizontal), direction);
        fits(mob, restrict, block).then_some(block)
    })
}

pub fn pos_away<C: MobView>(
    mob: &mut C,
    horizontal: i32,
    vertical: i32,
    avoid: [f64; 3],
) -> Option<[f64; 3]> {
    let [x, _, z] = mob.body().position();
    pos_in_direction(
        mob,
        horizontal,
        vertical,
        [x - avoid[0], z - avoid[2]],
        AWAY_SPREAD,
    )
}

pub fn pos_towards<C: MobView>(
    mob: &mut C,
    horizontal: i32,
    vertical: i32,
    towards: [f64; 3],
    spread: f64,
) -> Option<[f64; 3]> {
    let [x, _, z] = mob.body().position();
    pos_in_direction(
        mob,
        horizontal,
        vertical,
        [towards[0] - x, towards[2] - z],
        spread,
    )
}

fn pos_in_direction<C: MobView>(
    mob: &mut C,
    horizontal: i32,
    vertical: i32,
    direction: [f64; 2],
    spread: f64,
) -> Option<[f64; 3]> {
    let restrict = restricted_mob(mob, f64::from(horizontal));
    generate(mob, |mob| {
        let direction = direction_within_radians(
            mob,
            [0.0, f64::from(horizontal)],
            [vertical, 0],
            direction,
            spread,
        )?;
        let block = toward_direction(mob, f64::from(horizontal), direction);
        fits(mob, restrict, block).then_some(block)
    })
}

pub fn hover_pos<C: MobView>(
    mob: &mut C,
    [horizontal, vertical]: [i32; 2],
    direction: [f64; 2],
    spread: f64,
    [hover_max, hover_min]: [i32; 2],
) -> Option<[f64; 3]> {
    let restrict = restricted_mob(mob, f64::from(horizontal));
    generate(mob, |mob| {
        let direction = direction_within_radians(
            mob,
            [0.0, f64::from(horizontal)],
            [vertical, 0],
            direction,
            spread,
        )?;
        let block = land_toward_direction(mob, f64::from(horizontal), restrict, direction)?;
        let amount = mob.random().next_int_bounded(hover_max - hover_min + 1) + hover_min;
        let block = move_up_to_above_solid(mob, block, amount);
        (!mob.is_water(block) && !mob.has_malus(block)).then_some(block)
    })
}

pub fn air_and_water_pos<C: MobView>(
    mob: &mut C,
    [horizontal, vertical]: [i32; 2],
    flying_height: i32,
    direction: [f64; 2],
    spread: f64,
) -> Option<[f64; 3]> {
    let restrict = restricted_mob(mob, f64::from(horizontal));
    generate(mob, |mob| {
        air_and_water_block(
            mob,
            [horizontal, vertical],
            flying_height,
            direction,
            spread,
            restrict,
        )
    })
}

pub fn air_pos_towards<C: MobView>(
    mob: &mut C,
    [horizontal, vertical]: [i32; 2],
    flying_height: i32,
    towards: [f64; 3],
    spread: f64,
) -> Option<[f64; 3]> {
    let [x, _, z] = mob.body().position();
    let direction = [towards[0] - x, towards[2] - z];
    let restrict = restricted_mob(mob, f64::from(horizontal));
    generate(mob, |mob| {
        air_and_water_block(
            mob,
            [horizontal, vertical],
            flying_height,
            direction,
            spread,
            restrict,
        )
        .filter(|block| !mob.is_water(*block))
    })
}

fn air_and_water_block<C: MobView>(
    mob: &mut C,
    [horizontal, vertical]: [i32; 2],
    flying_height: i32,
    direction: [f64; 2],
    spread: f64,
    restrict: bool,
) -> Option<[i32; 3]> {
    let direction = direction_within_radians(
        mob,
        [0.0, f64::from(horizontal)],
        [vertical, flying_height],
        direction,
        spread,
    )?;
    let block = toward_direction(mob, f64::from(horizontal), direction);
    if mob.outside_build_height(block[1]) || restrict && !within_home(mob, block) {
        return None;
    }
    let block = move_up_out_of_solid(mob, block);
    (!mob.has_malus(block)).then_some(block)
}

fn direction_within_radians<C: MobView>(
    mob: &mut C,
    [min_horizontal, max_horizontal]: [f64; 2],
    [vertical, flying_height]: [i32; 2],
    [x_dir, z_dir]: [f64; 2],
    spread: f64,
) -> Option<[i32; 3]> {
    let random = mob.random();
    let center = atan2(z_dir, x_dir) - RIGHT_ANGLE;
    let y_radians = center + f64::from(2.0 * random.next_float() - 1.0) * spread;
    let distance = lerp(random.next_double().sqrt(), min_horizontal, max_horizontal) * SQRT_OF_TWO;
    let xt = -distance * calcite_math::sin(y_radians);
    let zt = distance * calcite_math::cos(y_radians);
    if xt.abs() > max_horizontal || zt.abs() > max_horizontal {
        return None;
    }
    let yt = random.next_int_bounded(2 * vertical + 1) - vertical + flying_height;
    Some([xt.floor() as i32, yt, zt.floor() as i32])
}

pub fn land_pos_away<C: MobView>(
    mob: &mut C,
    [min_horizontal, max_horizontal]: [f64; 2],
    vertical: i32,
    avoid: [f64; 3],
) -> Option<[f64; 3]> {
    let [x, y, z] = mob.body().position();
    let away = [x - avoid[0], y - avoid[1], z - avoid[2]];
    let direction = if (away[0] * away[0] + away[1] * away[1] + away[2] * away[2]).sqrt() == 0.0 {
        let random = mob.random();
        let x = random.next_double() - CENTER;
        [x, random.next_double() - CENTER]
    } else {
        [away[0], away[2]]
    };
    let restrict = restricted_mob(mob, max_horizontal);
    generate(mob, |mob| {
        let direction = direction_within_radians(
            mob,
            [min_horizontal, max_horizontal],
            [vertical, 0],
            direction,
            RIGHT_ANGLE,
        )?;
        let block = land_toward_direction(mob, max_horizontal, restrict, direction)?;
        land_out_of_solid(mob, block)
    })
}

fn lerp(delta: f64, start: f64, end: f64) -> f64 {
    start + delta * (end - start)
}

pub fn land_random_pos<C: MobView>(
    mob: &mut C,
    horizontal: i32,
    vertical: i32,
) -> Option<[f64; 3]> {
    land_random_pos_weighted(mob, horizontal, vertical, |mob, block| {
        f64::from(mob.walk_target_value(block))
    })
}

pub fn land_random_pos_weighted<C: MobView>(
    mob: &mut C,
    horizontal: i32,
    vertical: i32,
    weigh: impl FnMut(&mut C, [i32; 3]) -> f64,
) -> Option<[f64; 3]> {
    let restrict = restricted_mob(mob, f64::from(horizontal));
    generate_weighted(
        mob,
        |mob| {
            let direction = random_direction(mob, horizontal, vertical);
            let block = land_toward_direction(mob, f64::from(horizontal), restrict, direction)?;
            land_out_of_solid(mob, block)
        },
        weigh,
    )
}

pub fn land_pos_towards<C: MobView>(
    mob: &mut C,
    horizontal: i32,
    vertical: i32,
    towards: [f64; 3],
) -> Option<[f64; 3]> {
    let [x, _, z] = mob.body().position();
    let direction = [towards[0] - x, towards[2] - z];
    let restrict = restricted_mob(mob, f64::from(horizontal));
    generate(mob, |mob| {
        let direction = direction_within_radians(
            mob,
            [0.0, f64::from(horizontal)],
            [vertical, 0],
            direction,
            RIGHT_ANGLE,
        )?;
        let block = land_toward_direction(mob, f64::from(horizontal), restrict, direction)?;
        land_out_of_solid(mob, block)
    })
}

fn land_out_of_solid<C: MobView>(mob: &mut C, block: [i32; 3]) -> Option<[i32; 3]> {
    let block = move_up_out_of_solid(mob, block);
    (!mob.is_water(block) && !mob.has_malus(block)).then_some(block)
}

fn land_toward_direction<C: MobView>(
    mob: &mut C,
    horizontal: f64,
    restrict: bool,
    direction: [i32; 3],
) -> Option<[i32; 3]> {
    let block = toward_direction(mob, horizontal, direction);
    let fits = !mob.outside_build_height(block[1])
        && !(restrict && !within_home(mob, block))
        && mob.stable_destination(block);
    fits.then_some(block)
}

fn fits<C: MobView>(mob: &mut C, restrict: bool, block: [i32; 3]) -> bool {
    !mob.outside_build_height(block[1])
        && !(restrict && !within_home(mob, block))
        && mob.stable_destination(block)
        && !mob.has_malus(block)
}

fn generate<C: MobView>(
    mob: &mut C,
    supplier: impl FnMut(&mut C) -> Option<[i32; 3]>,
) -> Option<[f64; 3]> {
    generate_weighted(mob, supplier, |mob, block| {
        f64::from(mob.walk_target_value(block))
    })
}

fn generate_weighted<C: MobView>(
    mob: &mut C,
    mut supplier: impl FnMut(&mut C) -> Option<[i32; 3]>,
    mut weigh: impl FnMut(&mut C, [i32; 3]) -> f64,
) -> Option<[f64; 3]> {
    let mut best_weight = f64::NEG_INFINITY;
    let mut best = None;
    for _ in 0..ATTEMPTS {
        if let Some(block) = supplier(mob) {
            let weight = weigh(mob, block);
            if weight > best_weight {
                best_weight = weight;
                best = Some(block);
            }
        }
    }
    best.map(|[x, y, z]| [f64::from(x) + CENTER, f64::from(y), f64::from(z) + CENTER])
}

fn random_direction<C: MobView>(mob: &mut C, horizontal: i32, vertical: i32) -> [i32; 3] {
    let random = mob.random();
    let x = random.next_int_bounded(2 * horizontal + 1) - horizontal;
    let y = random.next_int_bounded(2 * vertical + 1) - vertical;
    let z = random.next_int_bounded(2 * horizontal + 1) - horizontal;
    [x, y, z]
}

fn toward_direction<C: MobView>(mob: &mut C, xz_dist: f64, direction: [i32; 3]) -> [i32; 3] {
    let [x, y, z] = mob.body().position();
    let mut xt = f64::from(direction[0]);
    let mut zt = f64::from(direction[2]);
    if let Some(home) = mob.home()
        && xz_dist > 1.0
    {
        let shift = mob.random().next_double() * xz_dist / 2.0;
        if x > f64::from(home.center[0]) {
            xt -= shift;
        } else {
            xt += shift;
        }
        let shift = mob.random().next_double() * xz_dist / 2.0;
        if z > f64::from(home.center[2]) {
            zt -= shift;
        } else {
            zt += shift;
        }
    }
    [
        (xt + x).floor() as i32,
        (f64::from(direction[1]) + y).floor() as i32,
        (zt + z).floor() as i32,
    ]
}

fn move_up_out_of_solid<C: MobView>(mob: &C, block: [i32; 3]) -> [i32; 3] {
    if !mob.is_solid(block) {
        return block;
    }
    let max_y = mob.max_y();
    let mut above = [block[0], block[1] + 1, block[2]];
    while above[1] <= max_y && mob.is_solid(above) {
        above[1] += 1;
    }
    above
}

fn move_up_to_above_solid<C: MobView>(mob: &C, block: [i32; 3], amount: i32) -> [i32; 3] {
    if !mob.is_solid(block) {
        return block;
    }
    let max_y = mob.max_y();
    let mut cursor = [block[0], block[1] + 1, block[2]];
    while cursor[1] <= max_y && mob.is_solid(cursor) {
        cursor[1] += 1;
    }
    let first_open = cursor[1];
    while cursor[1] <= max_y && cursor[1] - first_open < amount {
        cursor[1] += 1;
        if mob.is_solid(cursor) {
            cursor[1] -= 1;
            break;
        }
    }
    cursor
}

fn restricted_mob<C: MobView>(mob: &C, horizontal: f64) -> bool {
    let Some(home) = mob.home() else {
        return false;
    };
    let [x, y, z] = mob.body().position();
    let [cx, cy, cz] = home.center.map(|value| f64::from(value) + CENTER);
    let (dx, dy, dz) = (cx - x, cy - y, cz - z);
    let distance = f64::from(home.radius) + horizontal + 1.0;
    dx * dx + dy * dy + dz * dz < distance * distance
}

pub fn within_home<C: MobView>(mob: &C, block: [i32; 3]) -> bool {
    let Some(home) = mob.home() else {
        return true;
    };
    let [dx, dy, dz] = [0, 1, 2].map(|axis| f64::from(home.center[axis]) - f64::from(block[axis]));
    dx * dx + dy * dy + dz * dz < f64::from(home.radius.wrapping_mul(home.radius))
}
