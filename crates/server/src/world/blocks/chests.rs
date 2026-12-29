use calcite_data::{BlockState, Direction};
use calcite_worldgen::feature::LevelReader;
use calcite_worldgen::feature::shape::chest_connection;

use super::{Level, Pos};
use crate::physics::Aabb;

const FACING: &str = "facing";
const TYPE: &str = "type";
const SINGLE: &str = "single";
const RIGHT: &str = "right";

pub fn chest_partner(level: &Level, state: BlockState, pos: Pos) -> Option<Pos> {
    let kind = value(state, TYPE)?;
    if kind == SINGLE {
        return None;
    }
    let partner = chest_connection(state)?.relative(pos);
    let neighbor = level.block(partner);
    let paired = neighbor.block() == state.block()
        && value(neighbor, TYPE).is_some_and(|other| other != SINGLE && other != kind)
        && facing(neighbor) == facing(state);
    paired.then_some(partner)
}

pub fn chest_is_first(state: BlockState) -> bool {
    value(state, TYPE) == Some(RIGHT)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChestHalves {
    Single(Pos),
    Double(Pos, Pos),
}

impl ChestHalves {
    pub fn positions(self) -> Vec<Pos> {
        match self {
            ChestHalves::Single(pos) => vec![pos],
            ChestHalves::Double(first, second) => vec![first, second],
        }
    }
}

pub fn blocked_by_block(level: &Level, pos: Pos) -> bool {
    let above = Direction::Up.relative(pos);
    level.redstone_conductor(level.block(above), above)
}

pub fn cat_seat([x, y, z]: Pos) -> Aabb {
    Aabb::new(
        [f64::from(x), f64::from(y + 1), f64::from(z)],
        [f64::from(x + 1), f64::from(y + 2), f64::from(z + 1)],
    )
}

pub fn chest_blocked(level: &Level, pos: Pos) -> bool {
    let seat = cat_seat(pos);
    blocked_by_block(level, pos) || level.sitting_cats.iter().any(|cat| cat.intersects(&seat))
}

pub fn chest_halves(
    level: &Level,
    state: BlockState,
    pos: Pos,
    blocked: impl Fn(Pos) -> bool,
) -> Option<ChestHalves> {
    let kind = level.block_entity(pos)?.kind;
    if blocked(pos) {
        return None;
    }
    let Some(partner) = chest_partner(level, state, pos) else {
        return Some(ChestHalves::Single(pos));
    };
    if blocked(partner) {
        return None;
    }
    if !level
        .block_entity(partner)
        .is_some_and(|entity| entity.kind == kind)
    {
        return Some(ChestHalves::Single(pos));
    }
    Some(if chest_is_first(state) {
        ChestHalves::Double(pos, partner)
    } else {
        ChestHalves::Double(partner, pos)
    })
}

fn facing(state: BlockState) -> Option<Direction> {
    value(state, FACING).and_then(Direction::from_name)
}

fn value(state: BlockState, name: &str) -> Option<&'static str> {
    let property = state.block().property(name)?;
    property.values().get(state.value(property)?).copied()
}
