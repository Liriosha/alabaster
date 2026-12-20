use calcite_data::{BlockState, Direction};
use calcite_worldgen::feature::shape::wire::connection_state;
use calcite_worldgen::feature::shape::{alternate_signal, tripwire_connects};

use super::super::super::Level;
use super::super::{PlaceContext, with, with_bool};
use super::FACING;

const HORIZONTAL: [Direction; 4] = [
    Direction::North,
    Direction::East,
    Direction::South,
    Direction::West,
];
const SIDE: &str = "side";

pub(super) fn wire(level: &Level, default: BlockState, context: &PlaceContext) -> BlockState {
    let cross = HORIZONTAL.iter().fold(default, |state, direction| {
        with(state, direction.name(), SIDE)
    });
    connection_state(level, cross, context.pos())
}

pub(super) fn diode(default: BlockState, context: &PlaceContext) -> BlockState {
    with(
        default,
        FACING,
        context.horizontal_direction().opposite().name(),
    )
}

pub(super) fn repeater(level: &Level, default: BlockState, context: &PlaceContext) -> BlockState {
    let state = diode(default, context);
    with_bool(
        state,
        "locked",
        alternate_signal(level, state, context.pos(), true) > 0,
    )
}

pub(super) fn tripwire(level: &Level, default: BlockState, context: &PlaceContext) -> BlockState {
    let pos = context.pos();
    HORIZONTAL.iter().fold(default, |state, direction| {
        with_bool(
            state,
            direction.name(),
            tripwire_connects(level.block(direction.relative(pos)), *direction),
        )
    })
}
