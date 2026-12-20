use calcite_data::BlockState;
use calcite_random::RandomSource;

use crate::feature::blocks::{block, offset, with};
use crate::feature::defs::FungusDef;
use crate::feature::level::FeatureLevel;
use crate::feature::traits::can_be_replaced;

const UPDATE_ALL: u32 = 3;
const UPDATE_CLIENTS: u32 = 2;
const NO_NEIGHBOR_UPDATE: u32 = 260;

fn replaceable<L: FeatureLevel>(
    def: &FungusDef,
    level: &L,
    position: [i32; 3],
    plants: bool,
) -> bool {
    can_be_replaced(level.block(position)) || plants && def.replaceable.test(level, position)
}

fn between(random: &mut impl RandomSource, min: i32, max: i32) -> i32 {
    if min >= max {
        min
    } else {
        random.next_int_bounded(max - min + 1) + min
    }
}

pub fn place<L: FeatureLevel>(
    def: &FungusDef,
    level: &mut L,
    random: &mut L::Random,
    origin: [i32; 3],
    gen_depth: Option<i32>,
) -> bool {
    if level.block(offset(origin, 0, -1, 0)).block() != def.base.get().block() {
        return false;
    }
    let mut height = between(random, 4, 13);
    if random.next_int_bounded(12) == 0 {
        height *= 2;
    }
    if !def.planted
        && let Some(depth) = gen_depth
        && origin[1] + height + 1 >= depth
    {
        return false;
    }
    let huge = !def.planted && random.next_float() < 0.06;
    level.set_block(random, origin, BlockState::AIR, NO_NEIGHBOR_UPDATE);
    stem(def, level, random, origin, height, huge);
    hat(def, level, random, origin, height, huge);
    true
}

fn clear_planted<L: FeatureLevel>(
    def: &FungusDef,
    level: &mut L,
    random: &mut L::Random,
    position: [i32; 3],
) {
    if def.planted && !level.block(offset(position, 0, -1, 0)).is_air() {
        level.destroy_block(random, position);
    }
}

fn stem<L: FeatureLevel>(
    def: &FungusDef,
    level: &mut L,
    random: &mut L::Random,
    origin: [i32; 3],
    height: i32,
    huge: bool,
) {
    let radius = i32::from(huge);
    for dx in -radius..=radius {
        for dz in -radius..=radius {
            let corner = huge && dx.abs() == radius && dz.abs() == radius;
            for dy in 0..height {
                let position = offset(origin, dx, dy, dz);
                if !replaceable(def, level, position, true) {
                    continue;
                }
                clear_planted(def, level, random, position);
                if def.planted || !corner || random.next_float() < 0.1 {
                    level.set_block(random, position, def.stem.get(), UPDATE_ALL);
                }
            }
        }
    }
}

fn hat<L: FeatureLevel>(
    def: &FungusDef,
    level: &mut L,
    random: &mut L::Random,
    origin: [i32; 3],
    height: i32,
    huge: bool,
) {
    let vines = def.hat.get().block().name() == "minecraft:nether_wart_block";
    let hat_height = (random.next_int_bounded(1 + height / 3) + 5).min(height);
    let start = height - hat_height;
    for dy in start..=height {
        let mut radius = if dy < height - random.next_int_bounded(3) {
            2
        } else {
            1
        };
        if hat_height > 8 && dy < start + 4 {
            radius = 3;
        }
        if huge {
            radius += 1;
        }
        for dx in -radius..=radius {
            for dz in -radius..=radius {
                let edge_x = dx == -radius || dx == radius;
                let edge_z = dz == -radius || dz == radius;
                let inside = !edge_x && !edge_z && dy != height;
                let corner = edge_x && edge_z;
                let position = offset(origin, dx, dy, dz);
                if !replaceable(def, level, position, false) {
                    continue;
                }
                clear_planted(def, level, random, position);
                if dy < start + 3 {
                    if !inside {
                        hat_drop(def, level, random, position, vines);
                    }
                } else if inside {
                    hat_block(
                        def,
                        level,
                        random,
                        position,
                        [0.1, 0.2, if vines { 0.1 } else { 0.0 }],
                    );
                } else if corner {
                    hat_block(
                        def,
                        level,
                        random,
                        position,
                        [0.01, 0.7, if vines { 0.083 } else { 0.0 }],
                    );
                } else {
                    hat_block(
                        def,
                        level,
                        random,
                        position,
                        [5.0e-4, 0.98, if vines { 0.07 } else { 0.0 }],
                    );
                }
            }
        }
    }
}

fn hat_block<L: FeatureLevel>(
    def: &FungusDef,
    level: &mut L,
    random: &mut L::Random,
    position: [i32; 3],
    [decor, hat, vines]: [f32; 3],
) {
    if random.next_float() < decor {
        level.set_block(random, position, def.decor.get(), UPDATE_ALL);
    } else if random.next_float() < hat {
        level.set_block(random, position, def.hat.get(), UPDATE_ALL);
        if random.next_float() < vines {
            weeping_vines(level, random, position);
        }
    }
}

fn hat_drop<L: FeatureLevel>(
    def: &FungusDef,
    level: &mut L,
    random: &mut L::Random,
    position: [i32; 3],
    vines: bool,
) {
    if level.block(offset(position, 0, -1, 0)).block() == def.hat.get().block() {
        level.set_block(random, position, def.hat.get(), UPDATE_ALL);
    } else if f64::from(random.next_float()) < 0.15 {
        level.set_block(random, position, def.hat.get(), UPDATE_ALL);
        if vines && random.next_int_bounded(11) == 0 {
            weeping_vines(level, random, position);
        }
    }
}

fn weeping_vines<L: FeatureLevel>(level: &mut L, random: &mut L::Random, hat: [i32; 3]) {
    let start = offset(hat, 0, -1, 0);
    if !level.is_empty_block(start) {
        return;
    }
    let mut height = between(random, 1, 5);
    if random.next_int_bounded(7) == 0 {
        height *= 2;
    }
    let head = block("minecraft:weeping_vines");
    let body = block("minecraft:weeping_vines_plant");
    let mut position = start;
    for index in 0..=height {
        if level.is_empty_block(position) {
            if index == height || !level.is_empty_block(offset(position, 0, -1, 0)) {
                let age = between(random, 23, 25).to_string();
                level.set_block(
                    random,
                    position,
                    with(head.default_state(), "age", &age),
                    UPDATE_CLIENTS,
                );
                break;
            }
            level.set_block(random, position, body.default_state(), UPDATE_CLIENTS);
        }
        position = offset(position, 0, -1, 0);
    }
}
