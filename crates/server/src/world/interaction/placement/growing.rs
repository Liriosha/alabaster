use calcite_data::{Block, BlockState, PlaceRule, is_plant_head};
use calcite_random::RandomSource;
use calcite_worldgen::feature::shape::coral_has_water;

use super::super::super::Level;
use super::super::{PlaceContext, with};
use super::full_water;

const AGE_BOUND: i32 = 25;
const CORAL_DELAY: i32 = 60;
const CORAL_SPREAD: i32 = 40;

fn grows_on_plant(level: &Level, block: Block, context: &PlaceContext) -> bool {
    let (head, body) = block.plant_parts();
    let Some(direction) = block.growth_direction() else {
        return false;
    };
    let next = level.block(direction.relative(context.pos())).block();
    next == head || next == body
}

pub fn roll_for_placement(level: &mut Level, block: Block, context: &mut PlaceContext) {
    let pos = context.pos();
    match block.place_rule() {
        PlaceRule::Coral if !coral_has_water(level, block.default_state(), pos) => {
            let delay = CORAL_DELAY + level.random.next_int_bounded(CORAL_SPREAD);
            level.schedule_tick(pos, block, delay);
        }
        PlaceRule::Kelp if !full_water(level, pos) => {}
        PlaceRule::Kelp | PlaceRule::GrowingPlant
            if is_plant_head(block) && !grows_on_plant(level, block, context) =>
        {
            context.age = Some(level.random.next_int_bounded(AGE_BOUND));
        }
        _ => {}
    }
}

pub(super) fn growing_plant(
    level: &Level,
    default: BlockState,
    context: &PlaceContext,
) -> BlockState {
    let block = default.block();
    if grows_on_plant(level, block, context) {
        return block.plant_parts().1.default_state();
    }
    match context.age {
        Some(age) => with(default, "age", &age.to_string()),
        None => default,
    }
}

pub(super) fn kelp(
    level: &Level,
    default: BlockState,
    context: &PlaceContext,
) -> Option<BlockState> {
    full_water(level, context.pos()).then(|| growing_plant(level, default, context))
}
