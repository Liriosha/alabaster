use calcite_data::{BlockState, Direction};
use calcite_worldgen::feature::survive::{is_scaffolding, scaffolding_distance};

use super::super::Level;
use super::placement::waterlogged;
use super::{NotPorted, PlaceContext, can_be_replaced, with, with_bool};

const MAX_HORIZONTAL: i32 = 7;
const UNSTABLE: i32 = 7;

pub enum Extended {
    At(PlaceContext),
    Refused,
    AboveLimit,
}

pub fn scaffolding_state(level: &Level, default: BlockState, context: &PlaceContext) -> BlockState {
    let pos = context.pos();
    let distance = scaffolding_distance(level, pos);
    let bottom = distance > 0 && !is_scaffolding(level.block(Direction::Down.relative(pos)));
    let state = with(
        waterlogged(level, default, pos),
        "distance",
        &distance.to_string(),
    );
    with_bool(state, "bottom", bottom)
}

pub fn extend_scaffolding(level: &Level, context: PlaceContext) -> Result<Extended, NotPorted> {
    let pos = context.pos();
    let block = level.block(pos);
    if !is_scaffolding(block) {
        let unstable = scaffolding_distance(level, pos) == UNSTABLE;
        return Ok(if unstable {
            Extended::Refused
        } else {
            Extended::At(context)
        });
    }
    let face = context.face();
    let direction = match (context.secondary, face) {
        (true, _) if context.inside() => face.opposite(),
        (true, _) => face,
        (false, Direction::Up) => context.horizontal_direction(),
        (false, _) => Direction::Up,
    };
    let mut horizontal = 0;
    let mut at = direction.relative(pos);
    while horizontal < MAX_HORIZONTAL {
        if !level.is_in_world_bounds(at) {
            return Ok(if at[1] > level.max_y() {
                Extended::AboveLimit
            } else {
                Extended::Refused
            });
        }
        let state = level.block(at);
        if !is_scaffolding(state) {
            if can_be_replaced(level, state, &context)? {
                return Ok(Extended::At(context.at(level, at, direction)?));
            }
            return Ok(Extended::Refused);
        }
        at = direction.relative(at);
        if direction.is_horizontal() {
            horizontal += 1;
        }
    }
    Ok(Extended::Refused)
}
