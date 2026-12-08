use calcite_data::{BlockState, Direction};
use calcite_worldgen::feature::shape::speleothem_placement;
use calcite_worldgen::feature::{chorus_connected, pale_moss_updated};

use super::super::super::Level;
use super::super::{NotPorted, PlaceContext, can_survive};
use super::waterlogged;

const DIRT: &str = "minecraft:dirt";

pub(super) fn speleothem(
    level: &Level,
    default: BlockState,
    context: &PlaceContext,
) -> Option<BlockState> {
    let vertical = if context.looking.pitch < 0.0 {
        Direction::Up
    } else {
        Direction::Down
    };
    let pos = context.pos();
    let state = speleothem_placement(level, default, pos, vertical.opposite(), !context.secondary)?;
    Some(waterlogged(level, state, pos))
}

pub(super) fn chorus_plant(level: &Level, context: &PlaceContext) -> BlockState {
    chorus_connected(level, context.pos())
}

pub(super) fn pale_moss_carpet(
    level: &Level,
    default: BlockState,
    context: &PlaceContext,
) -> BlockState {
    pale_moss_updated(default, level, context.pos(), true)
}

pub(super) fn dirt_path(
    level: &Level,
    default: BlockState,
    context: &PlaceContext,
) -> Result<BlockState, NotPorted> {
    if can_survive(level, default, context.pos())? {
        return Ok(default);
    }
    Ok(calcite_data::Block::from_name(DIRT)
        .ok_or(NotPorted)?
        .default_state())
}
