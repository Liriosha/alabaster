use calcite_data::{BlockState, Direction};

use super::{ShapeClass, ShapeLevel, Update};
use crate::feature::blocks::{flag, property};
use crate::feature::level::LevelReader;

const DIE_DELAY: i32 = 60;
const DIE_SPREAD: i32 = 40;

pub(super) fn update_shape<L: ShapeLevel + ?Sized>(
    update: &Update,
    level: &mut L,
    class: ShapeClass,
    state: BlockState,
) -> Option<BlockState> {
    let direction = update.direction;
    let breaks = |level: &L| !update.survives(level, state);
    match class {
        ShapeClass::Coral => {
            schedule_death(level, state, update.position);
            None
        }
        ShapeClass::LivingCoralPlant => {
            if direction == Direction::Down && breaks(level) {
                return Some(BlockState::AIR);
            }
            schedule_death(level, state, update.position);
            update.waterlogged_tick(level, state);
            None
        }
        ShapeClass::LivingCoralWallFan => {
            if direction.opposite() == facing(state) && breaks(level) {
                return Some(BlockState::AIR);
            }
            update.waterlogged_tick(level, state);
            schedule_death(level, state, update.position);
            None
        }
        ShapeClass::CoralPlant => {
            update.waterlogged_tick(level, state);
            (direction == Direction::Down && breaks(level)).then_some(BlockState::AIR)
        }
        ShapeClass::CoralWallFan => {
            update.waterlogged_tick(level, state);
            Some(if direction.opposite() == facing(state) && breaks(level) {
                BlockState::AIR
            } else {
                state
            })
        }
        other => unreachable!("{other:?} isn't a coral's shape class"),
    }
}

fn facing(state: BlockState) -> Direction {
    property(state, "facing")
        .and_then(Direction::from_name)
        .expect("a wall fan faces a direction")
}

fn schedule_death<L: ShapeLevel + ?Sized>(level: &mut L, state: BlockState, position: [i32; 3]) {
    if !coral_has_water(level, state, position) {
        let delay = DIE_DELAY + level.next_int(DIE_SPREAD);
        level.schedule_block_tick(position, state.block(), delay);
    }
}

pub fn coral_has_water<L: LevelReader + ?Sized>(
    level: &L,
    state: BlockState,
    position: [i32; 3],
) -> bool {
    flag(state, "waterlogged")
        || Direction::ALL
            .iter()
            .any(|direction| level.fluid(direction.relative(position)).is_water())
}
