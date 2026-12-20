use calcite_data::{BlockState, Direction};
use calcite_physics::SupportType;

use super::{ShapeClass, ShapeLevel, Update, shape_classes};
use crate::feature::blocks::{property, with, with_flag};
use crate::feature::level::LevelReader;
use crate::feature::survive::{bell_support, face_connected, lantern_connected};

fn facing(state: BlockState) -> Direction {
    property(state, "facing")
        .and_then(Direction::from_name)
        .expect("the block faces a direction")
}

pub(super) fn update_shape<L: ShapeLevel + ?Sized>(
    update: &Update,
    level: &mut L,
    class: ShapeClass,
    state: BlockState,
) -> Option<BlockState> {
    let direction = update.direction;
    let breaks = |level: &L| !update.survives(level, state);
    match class {
        ShapeClass::Door => door(update, level, state),
        ShapeClass::Bed => bed(state, direction, update.neighbor),
        ShapeClass::StandsOnBelow => {
            (direction == Direction::Down && breaks(level)).then_some(BlockState::AIR)
        }
        ShapeClass::WallTorch => Some(if direction.opposite() == facing(state) && breaks(level) {
            BlockState::AIR
        } else {
            state
        }),
        ShapeClass::HangsOnWall => {
            (direction.opposite() == facing(state) && breaks(level)).then_some(BlockState::AIR)
        }
        ShapeClass::Ladder => {
            if direction.opposite() == facing(state) && breaks(level) {
                return Some(BlockState::AIR);
            }
            update.waterlogged_tick(level, state);
            None
        }
        ShapeClass::FaceAttached => (face_connected(state).opposite() == direction
            && breaks(level))
        .then_some(BlockState::AIR),
        ShapeClass::FenceGate => fence_gate(update, level, state),
        ShapeClass::CeilingHangingSign => {
            (direction == Direction::Up && breaks(level)).then_some(BlockState::AIR)
        }
        ShapeClass::WallHangingSign => (direction.axis() == facing(state).clockwise().axis()
            && breaks(level))
        .then_some(BlockState::AIR),
        ShapeClass::Lantern => {
            update.waterlogged_tick(level, state);
            (lantern_connected(state).opposite() == direction && breaks(level))
                .then_some(BlockState::AIR)
        }
        ShapeClass::Amethyst => {
            update.waterlogged_tick(level, state);
            (direction == facing(state).opposite() && breaks(level)).then_some(BlockState::AIR)
        }
        ShapeClass::Bell => bell(update, level, state),
        ShapeClass::PistonHead => {
            (direction.opposite() == facing(state) && breaks(level)).then_some(BlockState::AIR)
        }
        other => unreachable!("{other:?} isn't an attached block's shape class"),
    }
}

fn bell<L: LevelReader + ?Sized>(
    update: &Update,
    level: &L,
    state: BlockState,
) -> Option<BlockState> {
    let direction = update.direction;
    let attachment = property(state, "attachment");
    let support = bell_support(state);
    if support == direction && attachment != Some("double_wall") && !update.survives(level, state) {
        return Some(BlockState::AIR);
    }
    if direction.axis() != facing(state).axis() {
        return None;
    }
    let neighbor = update.neighbor;
    let neighbor_position = direction.relative(update.position);
    if attachment == Some("double_wall")
        && !level.face_sturdy(neighbor, neighbor_position, direction, SupportType::Full)
    {
        return Some(with(
            with(state, "attachment", "single_wall"),
            "facing",
            direction.opposite().name(),
        ));
    }
    let joins = attachment == Some("single_wall")
        && support.opposite() == direction
        && level.face_sturdy(
            neighbor,
            neighbor_position,
            facing(state),
            SupportType::Full,
        );
    joins.then(|| with(state, "attachment", "double_wall"))
}

fn fence_gate<L: LevelReader + ?Sized>(
    update: &Update,
    level: &L,
    state: BlockState,
) -> Option<BlockState> {
    let direction = update.direction;
    if facing(state).clockwise().axis() != direction.axis() {
        return None;
    }
    let behind = level.block(direction.opposite().relative(update.position));
    Some(with_flag(
        state,
        "in_wall",
        update.neighbor.in_walls() || behind.in_walls(),
    ))
}

fn door<L: ShapeLevel + ?Sized>(
    update: &Update,
    level: &L,
    state: BlockState,
) -> Option<BlockState> {
    let direction = update.direction;
    let half = property(state, "half");
    let lower = half == Some("lower");
    if direction.is_horizontal() || lower != (direction == Direction::Up) {
        return (lower && direction == Direction::Down && !update.survives(level, state))
            .then_some(BlockState::AIR);
    }
    let neighbor = update.neighbor;
    let door = shape_classes(neighbor.block()).contains(&ShapeClass::Door);
    Some(match half {
        Some(half) if door && property(neighbor, "half") != Some(half) => {
            with(neighbor, "half", half)
        }
        _ => BlockState::AIR,
    })
}

fn bed(state: BlockState, direction: Direction, neighbor: BlockState) -> Option<BlockState> {
    let part = property(state, "part");
    let toward_partner = if part == Some("foot") {
        facing(state)
    } else {
        facing(state).opposite()
    };
    if direction != toward_partner {
        return None;
    }
    if neighbor.block() == state.block() && property(neighbor, "part") != part {
        return Some(with(
            state,
            "occupied",
            property(neighbor, "occupied").unwrap_or("false"),
        ));
    }
    Some(BlockState::AIR)
}
