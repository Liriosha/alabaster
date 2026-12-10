use std::sync::LazyLock;

use calcite_data::{Block, BlockState, Direction};
use calcite_physics::SupportType;

use crate::feature::blocks::{block, property, tag, with, with_flag};
use crate::feature::level::LevelReader;
use crate::feature::traits::is_flammable;

const FACES: [Direction; 5] = [
    Direction::Up,
    Direction::North,
    Direction::South,
    Direction::West,
    Direction::East,
];

static FIRE: LazyLock<Block> = LazyLock::new(|| block("minecraft:fire"));
static SOUL_FIRE: LazyLock<Block> = LazyLock::new(|| block("minecraft:soul_fire"));

pub fn fire_state<L: LevelReader + ?Sized>(level: &L, position: [i32; 3]) -> BlockState {
    let below_position = Direction::Down.relative(position);
    let below = level.block(below_position);
    if tag("minecraft:soul_fire_base_blocks").contains(below.block()) {
        return SOUL_FIRE.default_state();
    }
    let fire = FIRE.default_state();
    if is_flammable(below)
        || level.face_sturdy(below, below_position, Direction::Up, SupportType::Full)
    {
        return fire;
    }
    FACES.iter().fold(fire, |state, &face| {
        with_flag(
            state,
            face.name(),
            is_flammable(level.block(face.relative(position))),
        )
    })
}

pub(super) fn fire_shape<L: LevelReader + ?Sized>(
    level: &L,
    state: BlockState,
    survives: bool,
    position: [i32; 3],
) -> BlockState {
    if !survives {
        return BlockState::AIR;
    }
    let placed = fire_state(level, position);
    match property(state, "age") {
        Some(age) if placed.block() == *FIRE => with(placed, "age", age),
        _ => placed,
    }
}
