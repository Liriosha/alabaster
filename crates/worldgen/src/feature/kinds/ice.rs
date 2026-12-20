use calcite_data::{BlockState, Direction};
use calcite_java::mth::ceil;
use calcite_random::RandomSource;

use crate::feature::blocks::{block, offset};
use crate::feature::defs::PredicateDef;
use crate::feature::level::FeatureLevel;

const UPDATE_ALL: u32 = 3;
const UPDATE_CLIENTS: u32 = 2;

pub fn blue_ice<L: FeatureLevel>(region: &mut L, random: &mut L::Random, origin: [i32; 3]) -> bool {
    if origin[1] > region.sea_level() - 1 {
        return false;
    }
    let water = block("minecraft:water");
    if region.block(origin).block() != water
        && region.block(offset(origin, 0, -1, 0)).block() != water
    {
        return false;
    }
    let packed = block("minecraft:packed_ice");
    let found = Direction::ALL.iter().any(|&direction| {
        direction != Direction::Down && region.block(direction.relative(origin)).block() == packed
    });
    if !found {
        return false;
    }
    let blue = block("minecraft:blue_ice");
    let ice = block("minecraft:ice");
    region.set_block(random, origin, blue.default_state(), UPDATE_CLIENTS);
    for _ in 0..200 {
        let dy = random.next_int_bounded(5) - random.next_int_bounded(6);
        let spread = if dy < 2 { 3 + dy / 2 } else { 3 };
        if spread < 1 {
            continue;
        }
        let dx = random.next_int_bounded(spread) - random.next_int_bounded(spread);
        let dz = random.next_int_bounded(spread) - random.next_int_bounded(spread);
        let position = offset(origin, dx, dy, dz);
        let here = region.block(position);
        let replaceable = here.is_air() || [water, packed, ice].contains(&here.block());
        if replaceable
            && Direction::ALL
                .iter()
                .any(|direction| region.block(direction.relative(position)).block() == blue)
        {
            region.set_block(random, position, blue.default_state(), UPDATE_CLIENTS);
        }
    }
    true
}

fn replace_spike_block<L: FeatureLevel>(
    region: &mut L,
    random: &mut L::Random,
    can_replace: &PredicateDef,
    state: BlockState,
    position: [i32; 3],
) {
    if region.block(position).is_air() || can_replace.test(region, position) {
        region.set_block(random, position, state, UPDATE_ALL);
    }
}

pub fn spike<L: FeatureLevel>(
    state: BlockState,
    can_place_on: &PredicateDef,
    can_replace: &PredicateDef,
    region: &mut L,
    random: &mut L::Random,
    mut origin: [i32; 3],
) -> bool {
    while region.is_empty_block(origin) && origin[1] > region.min_y() + 2 {
        origin = offset(origin, 0, -1, 0);
    }
    if !can_place_on.test(region, origin) {
        return false;
    }
    origin = offset(origin, 0, random.next_int_bounded(4), 0);
    let height = random.next_int_bounded(4) + 7;
    let width = height / 4 + random.next_int_bounded(2);
    if width > 1 && random.next_int_bounded(60) == 0 {
        origin = offset(origin, 0, 10 + random.next_int_bounded(30), 0);
    }
    for dy in 0..height {
        let scale = (1.0 - dy as f32 / height as f32) * width as f32;
        let reach = ceil(scale);
        for dx in -reach..=reach {
            let x = dx.abs() as f32 - 0.25;
            for dz in -reach..=reach {
                let z = dz.abs() as f32 - 0.25;
                let inside = dx == 0 && dz == 0 || x * x + z * z <= scale * scale;
                if !inside {
                    continue;
                }
                let edge = dx == -reach || dx == reach || dz == -reach || dz == reach;
                if edge && random.next_float() > 0.75 {
                    continue;
                }
                replace_spike_block(
                    region,
                    random,
                    can_replace,
                    state,
                    offset(origin, dx, dy, dz),
                );
                if dy != 0 && reach > 1 {
                    replace_spike_block(
                        region,
                        random,
                        can_replace,
                        state,
                        offset(origin, dx, -dy, dz),
                    );
                }
            }
        }
    }
    let pillar = (width - 1).clamp(0, 1);
    for dx in -pillar..=pillar {
        for dz in -pillar..=pillar {
            let mut cursor = offset(origin, dx, -1, dz);
            let mut run = if dx.abs() == 1 && dz.abs() == 1 {
                random.next_int_bounded(5)
            } else {
                50
            };
            while cursor[1] > 50 {
                let here = region.block(cursor);
                if !here.is_air() && !can_replace.test(region, cursor) && here != state {
                    break;
                }
                region.set_block(random, cursor, state, UPDATE_ALL);
                cursor = offset(cursor, 0, -1, 0);
                run -= 1;
                if run <= 0 {
                    cursor = offset(cursor, 0, -(random.next_int_bounded(5) + 1), 0);
                    run = random.next_int_bounded(5);
                }
            }
        }
    }
    true
}
