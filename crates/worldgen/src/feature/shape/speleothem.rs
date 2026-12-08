use std::sync::LazyLock;

use calcite_data::{Block, BlockState, Direction};
use calcite_physics::SupportType;

use super::ShapeLevel;
use crate::feature::blocks::{property, with};
use crate::feature::level::LevelReader;
use crate::tags::BlockTag;

static SPELEOTHEMS: LazyLock<BlockTag> = LazyLock::new(|| BlockTag::load("minecraft:speleothems"));

fn tip(state: BlockState) -> Direction {
    property(state, "vertical_direction")
        .and_then(Direction::from_name)
        .expect("a speleothem points up or down")
}

fn points(state: BlockState, direction: Direction) -> bool {
    SPELEOTHEMS.contains(state.block()) && tip(state) == direction
}

pub fn survives<L: LevelReader + ?Sized>(state: BlockState, level: &L, position: [i32; 3]) -> bool {
    valid_placement(level, state.block(), position, tip(state))
}

fn valid_placement<L: LevelReader + ?Sized>(
    level: &L,
    block: Block,
    position: [i32; 3],
    direction: Direction,
) -> bool {
    let behind_position = direction.opposite().relative(position);
    let behind = level.block(behind_position);
    level.face_sturdy(behind, behind_position, direction, SupportType::Full)
        || points(behind, direction) && behind.block() == block
}

pub fn placement_state<L: LevelReader + ?Sized>(
    level: &L,
    default: BlockState,
    position: [i32; 3],
    tip: Direction,
    merge: bool,
) -> Option<BlockState> {
    let block = default.block();
    let direction = if valid_placement(level, block, position, tip) {
        tip
    } else if valid_placement(level, block, position, tip.opposite()) {
        tip.opposite()
    } else {
        return None;
    };
    let state = with(default, "vertical_direction", direction.name());
    Some(with(
        state,
        "thickness",
        thickness(level, block, merge, position, direction),
    ))
}

fn thickness<L: LevelReader + ?Sized>(
    level: &L,
    block: Block,
    merged: bool,
    position: [i32; 3],
    direction: Direction,
) -> &'static str {
    let front = level.block(direction.relative(position));
    if points(front, direction.opposite()) && front.block() == block {
        return if !merged && property(front, "thickness") != Some("tip_merge") {
            "tip"
        } else {
            "tip_merge"
        };
    }
    if !points(front, direction) {
        return "tip";
    }
    if matches!(property(front, "thickness"), Some("tip" | "tip_merge")) {
        return "frustum";
    }
    if points(
        level.block(direction.opposite().relative(position)),
        direction,
    ) {
        "middle"
    } else {
        "base"
    }
}

pub(super) fn update_shape<L: ShapeLevel + ?Sized>(
    level: &mut L,
    state: BlockState,
    position: [i32; 3],
    neighbor: Direction,
) -> BlockState {
    if neighbor.is_horizontal() {
        return state;
    }
    let direction = tip(state);
    if direction == Direction::Down && level.has_block_tick(position, state.block()) {
        return state;
    }
    if neighbor == direction.opposite() && !survives(state, level, position) {
        level.schedule_block_tick(
            position,
            state.block(),
            if direction == Direction::Down { 2 } else { 1 },
        );
        return state;
    }
    let merged = property(state, "thickness") == Some("tip_merge");
    with(
        state,
        "thickness",
        thickness(level, state.block(), merged, position, direction),
    )
}
