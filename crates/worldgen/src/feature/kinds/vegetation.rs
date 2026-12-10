use calcite_data::BlockState;
use calcite_random::RandomSource;

use crate::feature::defs::{BlockColumnDef, PlacedId, ProviderDef, Weighted};
use crate::feature::level::FeatureLevel;
use crate::feature::placement::place as place_placed;
use crate::feature::survive::can_survive;
use crate::feature::traits::{can_be_replaced, fluid, survive_rule};

const UPDATE_CLIENTS: u32 = 2;
const TICK_DELAY: i32 = 1;

pub fn simple_block<L: FeatureLevel>(
    state: &ProviderDef,
    schedule_tick: bool,
    region: &mut L,
    random: &mut L::Random,
    origin: [i32; 3],
) -> bool {
    let Some(placed) = state.optional_state(region, random, origin) else {
        return false;
    };
    if !can_survive(placed, region, origin) {
        return false;
    }
    if survive_rule(placed.block()).double_plant {
        let above = [origin[0], origin[1] + 1, origin[2]];
        let above_state = region.block(above);
        if !above_state.is_air()
            && (fluid(placed) != fluid(above_state) || !can_be_replaced(above_state))
        {
            return false;
        }
        place_double_plant(region, random, placed, origin);
    } else if placed.block().name() == "minecraft:pale_moss_carpet" {
        crate::feature::kinds::mossy_carpet::place_at(region, random, origin);
    } else {
        region.set_block(random, origin, placed, UPDATE_CLIENTS);
    }
    if schedule_tick {
        let block = region.block(origin).block();
        region.schedule_tick(origin, block, TICK_DELAY);
    }
    true
}

fn place_double_plant<L: FeatureLevel>(
    region: &mut L,
    random: &mut L::Random,
    state: BlockState,
    lower: [i32; 3],
) {
    let upper = [lower[0], lower[1] + 1, lower[2]];
    for (position, half) in [(lower, "lower"), (upper, "upper")] {
        let mut part = state
            .with_named("half", half)
            .expect("a double plant has halves");
        if part.block().property("waterlogged").is_some() {
            let water = if region.fluid(position).is_water() {
                "true"
            } else {
                "false"
            };
            part = part
                .with_named("waterlogged", water)
                .expect("the plant can be waterlogged");
        }
        region.set_block(random, position, part, UPDATE_CLIENTS);
    }
}

pub fn block_column<L: FeatureLevel>(
    def: &BlockColumnDef,
    region: &mut L,
    random: &mut L::Random,
    origin: [i32; 3],
) -> bool {
    let mut heights: Vec<i32> = def
        .layers
        .iter()
        .map(|(height, _)| height.sample(random))
        .collect();
    let total: i32 = heights.iter().sum();
    if total == 0 {
        return false;
    }
    let mut next = def.direction.relative(origin);
    for placed in 0..total {
        if !def.allowed.test(region, next) {
            truncate(&mut heights, total - placed, def.prioritize_tip);
            break;
        }
        next = def.direction.relative(next);
    }
    let mut position = origin;
    for ((_, provider), &count) in def.layers.iter().zip(&heights) {
        for _ in 0..count {
            let state = provider.state(region, random, position);
            region.set_block(random, position, state, UPDATE_CLIENTS);
            position = def.direction.relative(position);
        }
    }
    true
}

fn truncate(heights: &mut [i32], mut remove: i32, prioritize_tip: bool) {
    let order: Vec<usize> = if prioritize_tip {
        (0..heights.len()).collect()
    } else {
        (0..heights.len()).rev().collect()
    };
    for index in order {
        if remove <= 0 {
            break;
        }
        let taken = heights[index].min(remove);
        remove -= taken;
        heights[index] -= taken;
    }
}

pub fn random_selector<L: FeatureLevel>(
    features: &[(PlacedId, f32)],
    default: PlacedId,
    region: &mut L,
    random: &mut L::Random,
    origin: [i32; 3],
) -> bool {
    for &(placed, chance) in features {
        if random.next_float() < chance {
            return place_placed(region, random, placed, origin, None);
        }
    }
    place_placed(region, random, default, origin, None)
}

pub fn weighted_selector<L: FeatureLevel>(
    list: &Weighted<PlacedId>,
    region: &mut L,
    random: &mut L::Random,
    origin: [i32; 3],
) -> bool {
    if list.total == 0 {
        return false;
    }
    let placed = *list.pick(random);
    place_placed(region, random, placed, origin, None)
}

pub fn simple_selector<L: FeatureLevel>(
    features: &[PlacedId],
    region: &mut L,
    random: &mut L::Random,
    origin: [i32; 3],
) -> bool {
    let placed = features[random.next_int_bounded(features.len() as i32) as usize];
    place_placed(region, random, placed, origin, None)
}

pub fn boolean_selector<L: FeatureLevel>(
    when_true: PlacedId,
    when_false: PlacedId,
    region: &mut L,
    random: &mut L::Random,
    origin: [i32; 3],
) -> bool {
    let placed = if random.next_boolean() {
        when_true
    } else {
        when_false
    };
    place_placed(region, random, placed, origin, None)
}

pub fn overlay<L: FeatureLevel>(
    features: &[PlacedId],
    region: &mut L,
    random: &mut L::Random,
    origin: [i32; 3],
) -> bool {
    let mut placed = false;
    for &feature in features {
        placed |= place_placed(region, random, feature, origin, None);
    }
    placed
}

pub fn sequence<L: FeatureLevel>(
    features: &[PlacedId],
    region: &mut L,
    random: &mut L::Random,
    origin: [i32; 3],
) -> bool {
    features
        .iter()
        .all(|&placed| place_placed(region, random, placed, origin, None))
}
