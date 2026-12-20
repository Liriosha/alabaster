use calcite_data::{Block, BlockState, Direction, PlaceRule};
use calcite_worldgen::feature::LevelReader;

use super::super::super::Level;
use super::super::super::blocks::Pos;
use super::super::{
    NotPorted, PlaceContext, can_be_replaced, has_neighbor_signal, value, with, with_bool,
    within_border,
};
use super::{FACING, HALF, WATERLOGGED};

const OPEN: &str = "open";
const POWERED: &str = "powered";
const LAYERS: &str = "layers";
const MAX_LAYERS: u32 = 8;

pub(super) fn bottom_half(context: &PlaceContext) -> bool {
    let face = context.face();
    face != Direction::Down && (face == Direction::Up || !context.clicked_above_half())
}

pub(super) fn slab(level: &Level, block: Block, context: &PlaceContext) -> BlockState {
    let pos = context.pos();
    let replaced = level.block(pos);
    if replaced.block() == block {
        return with_bool(with(replaced, "type", "double"), WATERLOGGED, false);
    }
    let water = replaced.fluid().is_water_source();
    let half = if bottom_half(context) {
        "bottom"
    } else {
        "top"
    };
    with_bool(
        with(block.default_state(), "type", half),
        WATERLOGGED,
        water,
    )
}

pub(super) fn door(
    level: &Level,
    default: BlockState,
    context: &PlaceContext,
) -> Result<Option<BlockState>, NotPorted> {
    let pos = context.pos();
    let above = Direction::Up.relative(pos);
    if pos[1] >= level.max_y() || !can_be_replaced(level, level.block(above), context)? {
        return Ok(None);
    }
    let powered = has_neighbor_signal(level, pos) || has_neighbor_signal(level, above);
    let direction = context.horizontal_direction();
    let state = with(default, FACING, direction.name());
    let state = with(state, "hinge", hinge(level, context, direction));
    let state = with_bool(with_bool(state, POWERED, powered), OPEN, powered);
    Ok(Some(with(state, HALF, "lower")))
}

fn is_lower_door(state: BlockState) -> bool {
    state.block().place_rule() == PlaceRule::Door && value(state, HALF) == Some("lower")
}

fn hinge(level: &Level, context: &PlaceContext, direction: Direction) -> &'static str {
    let pos = context.pos();
    let above = Direction::Up.relative(pos);
    let full = |at: Pos| level.collision_shape_full_block(level.block(at), at);
    let (left, right) = (direction.counter_clockwise(), direction.clockwise());
    let (left_pos, right_pos) = (left.relative(pos), right.relative(pos));
    let balance = -i32::from(full(left_pos)) - i32::from(full(left.relative(above)))
        + i32::from(full(right_pos))
        + i32::from(full(right.relative(above)));
    let door_left = is_lower_door(level.block(left_pos));
    let door_right = is_lower_door(level.block(right_pos));
    if door_left && !door_right || balance > 0 {
        return "right";
    }
    if door_right && !door_left || balance < 0 {
        return "left";
    }
    let [step_x, _, step_z] = direction.offset();
    let [click_x, _, click_z] = context.location();
    let (click_x, click_z) = (click_x - f64::from(pos[0]), click_z - f64::from(pos[2]));
    let left_side = (step_x >= 0 || click_z >= 0.5)
        && (step_x <= 0 || click_z <= 0.5)
        && (step_z >= 0 || click_x <= 0.5)
        && (step_z <= 0 || click_x >= 0.5);
    if left_side { "left" } else { "right" }
}

pub(super) fn trapdoor(level: &Level, default: BlockState, context: &PlaceContext) -> BlockState {
    let face = context.face();
    let state = if !context.replacing_clicked() && face.is_horizontal() {
        let half = if context.clicked_above_half() {
            "top"
        } else {
            "bottom"
        };
        with(with(default, FACING, face.name()), HALF, half)
    } else {
        let half = if face == Direction::Up {
            "bottom"
        } else {
            "top"
        };
        with(
            with(
                default,
                FACING,
                context.horizontal_direction().opposite().name(),
            ),
            HALF,
            half,
        )
    };
    if has_neighbor_signal(level, context.pos()) {
        return with_bool(with_bool(state, OPEN, true), POWERED, true);
    }
    state
}

pub(super) fn fence_gate(level: &Level, default: BlockState, context: &PlaceContext) -> BlockState {
    let pos = context.pos();
    let open = has_neighbor_signal(level, pos);
    let direction = context.horizontal_direction();
    let wall = |side: Direction| level.block(side.relative(pos)).in_walls();
    let in_wall = if direction.axis() == Direction::North.axis() {
        wall(Direction::West) || wall(Direction::East)
    } else {
        wall(Direction::North) || wall(Direction::South)
    };
    let state = with_bool(
        with_bool(with(default, FACING, direction.name()), OPEN, open),
        POWERED,
        open,
    );
    with_bool(state, "in_wall", in_wall)
}

pub(super) fn snow_layer(level: &Level, block: Block, context: &PlaceContext) -> BlockState {
    let state = level.block(context.pos());
    if state.block() != block {
        return block.default_state();
    }
    let layers: u32 = value(state, LAYERS)
        .and_then(|layers| layers.parse().ok())
        .unwrap_or(1);
    with(state, LAYERS, &(layers + 1).min(MAX_LAYERS).to_string())
}

pub(super) fn bed(
    level: &Level,
    default: BlockState,
    context: &PlaceContext,
) -> Result<Option<BlockState>, NotPorted> {
    let facing = context.horizontal_direction();
    let head = facing.relative(context.pos());
    let fits =
        can_be_replaced(level, level.block(head), context)? && within_border(&level.border, head);
    Ok(fits.then(|| with(default, FACING, facing.name())))
}
