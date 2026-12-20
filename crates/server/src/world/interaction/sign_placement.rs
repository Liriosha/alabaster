use calcite_data::{BlockState, Direction};
use calcite_java::round_float;
use calcite_physics::SupportType;
use calcite_worldgen::feature::LevelReader;

use super::super::Level;
use super::super::blocks::Pos;
use super::{NotPorted, PlaceContext, can_survive, facing, has_tag, value, with, with_bool};

const ROTATION: &str = "rotation";
const ATTACHED: &str = "attached";
const FACING: &str = "facing";
const WATERLOGGED: &str = "waterlogged";
const ALL_HANGING_SIGNS: &str = "minecraft:all_hanging_signs";
const WALL_HANGING_SIGNS: &str = "minecraft:wall_hanging_signs";
const SEGMENTS: f32 = 16.0;
const SEGMENT_MASK: i32 = 15;
const HALF_TURN: f32 = 180.0;
const FULL_TURN: f32 = 360.0;

pub fn segment_of_degrees(degrees: f32) -> i32 {
    round_float(degrees * (SEGMENTS / FULL_TURN)) & SEGMENT_MASK
}

pub fn data_2d(direction: Direction) -> i32 {
    match direction {
        Direction::South => 0,
        Direction::West => 1,
        Direction::North => 2,
        Direction::East => 3,
        Direction::Up | Direction::Down => -1,
    }
}

pub fn segment_of_direction(direction: Direction) -> i32 {
    if direction.is_horizontal() {
        data_2d(direction) << 2
    } else {
        0
    }
}

pub fn degrees_of_segment(segment: i32) -> f32 {
    let degrees = (segment & SEGMENT_MASK) as f32 * (FULL_TURN / SEGMENTS);
    if degrees >= HALF_TURN {
        degrees - FULL_TURN
    } else {
        degrees
    }
}

fn direction_of_segment(segment: i32) -> Option<Direction> {
    match segment {
        0 => Some(Direction::North),
        4 => Some(Direction::East),
        8 => Some(Direction::South),
        12 => Some(Direction::West),
        _ => None,
    }
}

fn rotation(state: BlockState) -> Option<i32> {
    value(state, ROTATION)?.parse().ok()
}

fn with_rotation(state: BlockState, segment: i32) -> BlockState {
    with(state, ROTATION, &segment.to_string())
}

fn waterlogged(level: &Level, state: BlockState, pos: Pos) -> BlockState {
    with_bool(
        state,
        WATERLOGGED,
        level.block(pos).fluid().is_water_source(),
    )
}

pub fn standing_sign(level: &Level, default: BlockState, context: &PlaceContext) -> BlockState {
    let state = with_rotation(default, segment_of_degrees(context.looking.yaw + HALF_TURN));
    waterlogged(level, state, context.pos())
}

pub fn wall_sign(
    level: &Level,
    default: BlockState,
    context: &PlaceContext,
) -> Result<Option<BlockState>, NotPorted> {
    let pos = context.pos();
    for direction in context.nearest_looking_directions() {
        if !direction.is_horizontal() {
            continue;
        }
        let state = with(default, FACING, direction.opposite().name());
        if can_survive(level, state, pos)? {
            return Ok(Some(waterlogged(level, state, pos)));
        }
    }
    Ok(None)
}

pub fn ceiling_hanging_sign(
    level: &Level,
    default: BlockState,
    context: &PlaceContext,
) -> BlockState {
    let pos = context.pos();
    let above_pos = Direction::Up.relative(pos);
    let above = level.block(above_pos);
    let direction = context.horizontal_direction();
    let mut middle =
        !level.collision_face_full(above, above_pos, Direction::Down) || context.secondary;
    if has_tag(above, ALL_HANGING_SIGNS) && !context.secondary {
        let above_direction = match facing(above) {
            Some(facing) => Some(facing),
            None => rotation(above).and_then(direction_of_segment),
        };
        if above_direction.is_some_and(|above_direction| above_direction.axis() == direction.axis())
        {
            middle = false;
        }
    }
    let segment = if middle {
        segment_of_degrees(context.looking.yaw + HALF_TURN)
    } else {
        segment_of_direction(direction.opposite())
    };
    let state = with_rotation(with_bool(default, ATTACHED, middle), segment);
    waterlogged(level, state, pos)
}

pub fn wall_hanging_sign(
    level: &Level,
    default: BlockState,
    context: &PlaceContext,
) -> Result<Option<BlockState>, NotPorted> {
    let pos = context.pos();
    for direction in context.nearest_looking_directions() {
        if !direction.is_horizontal() || direction.axis() == context.face().axis() {
            continue;
        }
        let state = with(default, FACING, direction.opposite().name());
        if can_survive(level, state, pos)? && can_hang(level, state, pos) {
            return Ok(Some(waterlogged(level, state, pos)));
        }
    }
    Ok(None)
}

pub fn can_hang(level: &Level, state: BlockState, pos: Pos) -> bool {
    let Some(facing) = facing(state) else {
        return false;
    };
    let (clockwise, counter_clockwise) = (facing.clockwise(), facing.counter_clockwise());
    can_attach_to(level, facing, clockwise.relative(pos), counter_clockwise)
        || can_attach_to(level, facing, counter_clockwise.relative(pos), clockwise)
}

fn can_attach_to(level: &Level, facing: Direction, attach: Pos, face: Direction) -> bool {
    let attached = level.block(attach);
    if has_tag(attached, WALL_HANGING_SIGNS) {
        return super::facing(attached).is_some_and(|other| other.axis() == facing.axis());
    }
    level.face_sturdy(attached, attach, face, SupportType::Full)
}
