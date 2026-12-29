use calcite_data::{Block, BlockState, Direction, PlaceRule, unwaxed_block, waxed_block};
use calcite_worldgen::feature::shape::{chest_can_connect_to, chest_connection};

use super::super::super::Level;
use super::super::super::blocks::{Pos, named};
use super::super::{PlaceContext, facing, value, with};
use super::{FACING, waterlogged};

const TYPE: &str = "type";
const SINGLE: &str = "single";
const LEFT: &str = "left";
const RIGHT: &str = "right";
const COPPER_CHESTS: [&str; 4] = [
    "minecraft:copper_chest",
    "minecraft:exposed_copper_chest",
    "minecraft:weathered_copper_chest",
    "minecraft:oxidized_copper_chest",
];

pub(super) fn chest(level: &Level, default: BlockState, context: &PlaceContext) -> BlockState {
    let pos = context.pos();
    let mut kind = SINGLE;
    let mut facing_direction = context.horizontal_direction().opposite();
    let face = context.face();
    if face.is_horizontal() && context.secondary {
        let neighbour = candidate_partner_facing(level, default, pos, face.opposite());
        if let Some(neighbour) = neighbour.filter(|neighbour| neighbour.axis() != face.axis()) {
            facing_direction = neighbour;
            kind = if neighbour.counter_clockwise() == face.opposite() {
                RIGHT
            } else {
                LEFT
            };
        }
    }
    if kind == SINGLE && !context.secondary {
        kind = chest_type(level, default, pos, facing_direction);
    }
    let state = with(with(default, FACING, facing_direction.name()), TYPE, kind);
    waterlogged(level, state, pos)
}

fn chest_type(
    level: &Level,
    chest: BlockState,
    pos: Pos,
    facing_direction: Direction,
) -> &'static str {
    if candidate_partner_facing(level, chest, pos, facing_direction.clockwise())
        == Some(facing_direction)
    {
        LEFT
    } else if candidate_partner_facing(level, chest, pos, facing_direction.counter_clockwise())
        == Some(facing_direction)
    {
        RIGHT
    } else {
        SINGLE
    }
}

fn candidate_partner_facing(
    level: &Level,
    chest: BlockState,
    pos: Pos,
    toward: Direction,
) -> Option<Direction> {
    let neighbour = level.block(toward.relative(pos));
    let single = chest_can_connect_to(chest, neighbour) && value(neighbour, TYPE) == Some(SINGLE);
    if single { facing(neighbour) } else { None }
}

pub(super) fn copper_chest(
    level: &Level,
    default: BlockState,
    context: &PlaceContext,
) -> BlockState {
    least_oxidized_of_connected(level, chest(level, default, context), context.pos())
}

pub fn chest_from_copper_block(
    level: &Level,
    copper: Block,
    facing_direction: Direction,
    pos: Pos,
) -> BlockState {
    let weathering = named(COPPER_CHESTS[copper_weather_state(copper)]);
    let block = if unwaxed_block(copper).is_some() {
        waxed_block(weathering).unwrap_or(weathering)
    } else {
        weathering
    };
    let default = block.default_state();
    let kind = chest_type(level, default, pos, facing_direction);
    let state = with(with(default, FACING, facing_direction.name()), TYPE, kind);
    least_oxidized_of_connected(level, state, pos)
}

pub fn copper_weather_state(copper: Block) -> usize {
    unwaxed_block(copper)
        .unwrap_or(copper)
        .weathering_age()
        .unwrap_or(0)
}

fn least_oxidized_of_connected(level: &Level, state: BlockState, pos: Pos) -> BlockState {
    let Some(direction) = chest_connection(state) else {
        return state;
    };
    let connected = level.block(direction.relative(pos));
    if value(state, TYPE) == Some(SINGLE)
        || connected.block().place_rule() != PlaceRule::CopperChest
    {
        return state;
    }
    let (mut placed, mut partner) = (state, connected);
    if is_waxed(state.block()) != is_waxed(connected.block()) {
        placed = unwaxed(placed);
        partner = unwaxed(partner);
    }
    let least_oxidized = if weather_state(state.block()) <= weather_state(connected.block()) {
        placed.block()
    } else {
        partner.block()
    };
    least_oxidized.with_properties_of(placed)
}

fn is_waxed(block: Block) -> bool {
    waxed_block(block).is_none()
}

fn unwaxed(state: BlockState) -> BlockState {
    if !is_waxed(state.block()) {
        return state;
    }
    unwaxed_block(state.block()).map_or(state, |block| block.with_properties_of(state))
}

fn weather_state(block: Block) -> usize {
    let unwaxed = if is_waxed(block) {
        unwaxed_block(block).unwrap_or(block)
    } else {
        block
    };
    unwaxed
        .weathering_age()
        .unwrap_or_else(|| panic!("{} is a copper chest with a weather state", unwaxed.name()))
}
