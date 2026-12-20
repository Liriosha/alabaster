use calcite_data::{BlockState, Direction};
use calcite_physics::SupportType;
use calcite_worldgen::feature::LevelReader;

use super::super::super::Level;
use super::super::super::blocks::Pos;
use super::super::sign_placement::segment_of_degrees;
use super::super::{
    NotPorted, PlaceContext, can_be_replaced, can_survive, facing, has_neighbor_signal, with,
    with_bool,
};
use super::{FACING, WATERLOGGED, full_water, waterlogged};

const ROTATION: &str = "rotation";
const ATTACHMENT: &str = "attachment";
const HALF_TURN: f32 = 180.0;

pub(super) fn face_attached(
    level: &Level,
    default: BlockState,
    context: &PlaceContext,
) -> Result<Option<BlockState>, NotPorted> {
    for direction in context.nearest_looking_directions() {
        let state = if direction.is_horizontal() {
            with(
                with(default, "face", "wall"),
                FACING,
                direction.opposite().name(),
            )
        } else {
            let face = if direction == Direction::Up {
                "ceiling"
            } else {
                "floor"
            };
            with(
                with(default, "face", face),
                FACING,
                context.horizontal_direction().name(),
            )
        };
        if can_survive(level, state, context.pos())? {
            return Ok(Some(state));
        }
    }
    Ok(None)
}

pub(super) fn wall_torch(
    level: &Level,
    default: BlockState,
    context: &PlaceContext,
) -> Result<Option<BlockState>, NotPorted> {
    let mut state = default;
    for direction in context.nearest_looking_directions() {
        if direction.is_horizontal() {
            state = with(state, FACING, direction.opposite().name());
            if can_survive(level, state, context.pos())? {
                return Ok(Some(state));
            }
        }
    }
    Ok(None)
}

pub(super) fn coral_wall_fan(
    level: &Level,
    default: BlockState,
    context: &PlaceContext,
) -> Result<Option<BlockState>, NotPorted> {
    let submerged = with_bool(default, WATERLOGGED, full_water(level, context.pos()));
    wall_torch(level, submerged, context)
}

pub(super) fn ladder(
    level: &Level,
    default: BlockState,
    context: &PlaceContext,
) -> Result<Option<BlockState>, NotPorted> {
    let pos = context.pos();
    if !context.replacing_clicked() {
        let face = context.face();
        let behind = level.block(face.opposite().relative(pos));
        if behind.block() == default.block() && facing(behind) == Some(face) {
            return Ok(None);
        }
    }
    Ok(wall_torch(level, default, context)?.map(|state| waterlogged(level, state, pos)))
}

pub(super) fn cocoa(
    level: &Level,
    default: BlockState,
    context: &PlaceContext,
) -> Result<Option<BlockState>, NotPorted> {
    let mut state = default;
    for direction in context.nearest_looking_directions() {
        if direction.is_horizontal() {
            state = with(state, FACING, direction.name());
            if can_survive(level, state, context.pos())? {
                return Ok(Some(state));
            }
        }
    }
    Ok(None)
}

pub(super) fn lantern(
    level: &Level,
    default: BlockState,
    context: &PlaceContext,
) -> Result<Option<BlockState>, NotPorted> {
    let pos = context.pos();
    for direction in context.nearest_looking_directions() {
        if !direction.is_horizontal() {
            let state = with_bool(default, "hanging", direction == Direction::Up);
            if can_survive(level, state, pos)? {
                return Ok(Some(waterlogged(level, state, pos)));
            }
        }
    }
    Ok(None)
}

pub(super) fn skull(level: &Level, default: BlockState, context: &PlaceContext) -> BlockState {
    let state = with_bool(
        default,
        "powered",
        has_neighbor_signal(level, context.pos()),
    );
    with(
        state,
        ROTATION,
        &segment_of_degrees(context.looking.yaw).to_string(),
    )
}

pub(super) fn banner(default: BlockState, context: &PlaceContext) -> BlockState {
    with(
        default,
        ROTATION,
        &segment_of_degrees(context.looking.yaw + HALF_TURN).to_string(),
    )
}

pub(super) fn wall_skull(
    level: &Level,
    default: BlockState,
    context: &PlaceContext,
) -> Result<Option<BlockState>, NotPorted> {
    let pos = context.pos();
    let mut state = with_bool(default, "powered", has_neighbor_signal(level, pos));
    for direction in context.nearest_looking_directions() {
        if direction.is_horizontal() {
            state = with(state, FACING, direction.opposite().name());
            if !can_be_replaced(level, level.block(direction.relative(pos)), context)? {
                return Ok(Some(state));
            }
        }
    }
    Ok(None)
}

pub(super) fn bell(
    level: &Level,
    default: BlockState,
    context: &PlaceContext,
) -> Result<Option<BlockState>, NotPorted> {
    let face = context.face();
    let pos = context.pos();
    if !face.is_horizontal() {
        let attachment = if face == Direction::Down {
            "ceiling"
        } else {
            "floor"
        };
        let state = with(
            with(default, ATTACHMENT, attachment),
            FACING,
            context.horizontal_direction().name(),
        );
        return Ok(can_survive(level, state, pos)?.then_some(state));
    }
    let sturdy = |side: Direction| {
        let beside = side.relative(pos);
        level.face_sturdy(
            level.block(beside),
            beside,
            side.opposite(),
            SupportType::Full,
        )
    };
    let (first, second) = if face.axis() == Direction::East.axis() {
        (Direction::West, Direction::East)
    } else {
        (Direction::North, Direction::South)
    };
    let wall = if sturdy(first) && sturdy(second) {
        "double_wall"
    } else {
        "single_wall"
    };
    let state = with(
        with(default, FACING, face.opposite().name()),
        ATTACHMENT,
        wall,
    );
    if can_survive(level, state, pos)? {
        return Ok(Some(state));
    }
    let below: Pos = Direction::Down.relative(pos);
    let floor = level.face_sturdy(level.block(below), below, Direction::Up, SupportType::Full);
    let state = with(state, ATTACHMENT, if floor { "floor" } else { "ceiling" });
    Ok(can_survive(level, state, pos)?.then_some(state))
}
