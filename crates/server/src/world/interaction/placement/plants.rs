use calcite_data::{Block, BlockState, Direction};
use calcite_worldgen::feature::leaf_distance;
use calcite_worldgen::feature::shape::concrete_powder_shape;
use calcite_worldgen::feature::survive::can_attach_to;

use super::super::super::Level;
use super::super::super::blocks::Pos;
use super::super::{
    NotPorted, PlaceContext, can_be_replaced, can_survive, has_tag, is_true, value, with, with_bool,
};
use super::{FACING, WATERLOGGED, full_water, waterlogged};

const HALF: &str = "half";
const AGE: &str = "age";
const MAX_STACK: u32 = 4;
const MAX_DISTANCE: i32 = 7;
const SEGMENTS: [&str; 2] = ["flower_amount", "segment_amount"];
const SUPPORTS_BAMBOO: &str = "minecraft:supports_bamboo";
const BAMBOO: &str = "minecraft:bamboo";
const BAMBOO_SAPLING: &str = "minecraft:bamboo_sapling";
const BIG_DRIPLEAF: &str = "minecraft:big_dripleaf";
const BIG_DRIPLEAF_STEM: &str = "minecraft:big_dripleaf_stem";

pub(super) fn double_plant(
    level: &Level,
    default: BlockState,
    context: &PlaceContext,
) -> Result<Option<BlockState>, NotPorted> {
    let pos = context.pos();
    let fits = pos[1] < level.max_y()
        && can_be_replaced(level, level.block(Direction::Up.relative(pos)), context)?;
    Ok(fits.then_some(default))
}

pub(super) fn small_dripleaf(
    level: &Level,
    default: BlockState,
    context: &PlaceContext,
) -> Result<Option<BlockState>, NotPorted> {
    let pos = context.pos();
    let state = double_plant(level, default, context)?;
    Ok(state.map(|state| {
        copy_waterlogged(
            level,
            pos,
            with(
                state,
                FACING,
                context.horizontal_direction().opposite().name(),
            ),
        )
    }))
}

pub(super) fn tall_seagrass(
    level: &Level,
    default: BlockState,
    context: &PlaceContext,
) -> Result<Option<BlockState>, NotPorted> {
    let state = double_plant(level, default, context)?;
    Ok(state.filter(|_| full_water(level, Direction::Up.relative(context.pos()))))
}

pub fn copy_waterlogged(level: &Level, pos: Pos, state: BlockState) -> BlockState {
    if state.block().property(WATERLOGGED).is_none() {
        return state;
    }
    with_bool(state, WATERLOGGED, level.block(pos).fluid().is_water())
}

pub fn upper_half(level: &Level, pos: Pos, state: BlockState) -> BlockState {
    let upper = with(state.block().default_state(), HALF, "upper");
    let upper = if state.block().property(FACING).is_some() {
        with(upper, FACING, value(state, FACING).unwrap_or("north"))
    } else {
        upper
    };
    copy_waterlogged(level, pos, upper)
}

fn amount(state: BlockState, property: &str) -> u32 {
    value(state, property)
        .and_then(|amount| amount.parse().ok())
        .unwrap_or(1)
}

pub fn segment_property(block: Block) -> &'static str {
    SEGMENTS
        .into_iter()
        .find(|name| block.property(name).is_some())
        .unwrap_or_else(|| panic!("{} has no segment amount", block.name()))
}

pub(super) fn stacked(
    level: &Level,
    default: BlockState,
    context: &PlaceContext,
    property: &str,
) -> BlockState {
    let clicked = level.block(context.pos());
    if clicked.block() == default.block() {
        return with(
            clicked,
            property,
            &(amount(clicked, property) + 1).min(MAX_STACK).to_string(),
        );
    }
    default
}

pub(super) fn segmented(level: &Level, default: BlockState, context: &PlaceContext) -> BlockState {
    let property = segment_property(default.block());
    let clicked = level.block(context.pos());
    if clicked.block() == default.block() {
        return stacked(level, default, context, property);
    }
    with(
        default,
        FACING,
        context.horizontal_direction().opposite().name(),
    )
}

pub(super) fn sea_pickle(level: &Level, default: BlockState, context: &PlaceContext) -> BlockState {
    if level.block(context.pos()).block() == default.block() {
        return stacked(level, default, context, "pickles");
    }
    waterlogged(level, default, context.pos())
}

pub(super) fn propagule(level: &Level, default: BlockState, context: &PlaceContext) -> BlockState {
    with(waterlogged(level, default, context.pos()), AGE, "4")
}

pub(super) fn big_dripleaf(
    level: &Level,
    default: BlockState,
    context: &PlaceContext,
) -> BlockState {
    let pos = context.pos();
    let below = level.block(Direction::Down.relative(pos));
    let name = below.block().name();
    let facing = if name == BIG_DRIPLEAF || name == BIG_DRIPLEAF_STEM {
        value(below, FACING).unwrap_or("north")
    } else {
        context.horizontal_direction().opposite().name()
    };
    with(waterlogged(level, default, pos), FACING, facing)
}

pub(super) fn bamboo(
    level: &Level,
    default: BlockState,
    context: &PlaceContext,
) -> Option<BlockState> {
    let pos = context.pos();
    if !level.block(pos).fluid().is_empty() {
        return None;
    }
    let below = level.block(Direction::Down.relative(pos));
    if !has_tag(below, SUPPORTS_BAMBOO) {
        return None;
    }
    let name = below.block().name();
    if name == BAMBOO_SAPLING {
        return Some(with(default, AGE, "0"));
    }
    if name == BAMBOO {
        let age = if value(below, AGE) == Some("0") {
            "0"
        } else {
            "1"
        };
        return Some(with(default, AGE, age));
    }
    let above = level.block(Direction::Up.relative(pos));
    if above.block().name() == BAMBOO {
        return Some(with(default, AGE, value(above, AGE).unwrap_or("0")));
    }
    Block::from_name(BAMBOO_SAPLING).map(Block::default_state)
}

pub(super) fn vine(
    level: &Level,
    default: BlockState,
    context: &PlaceContext,
) -> Option<BlockState> {
    let pos = context.pos();
    let clicked = level.block(pos);
    let clicked_vine = clicked.block() == default.block();
    let result = if clicked_vine { clicked } else { default };
    for direction in context.nearest_looking_directions() {
        if direction == Direction::Down {
            continue;
        }
        let occupied = clicked_vine && is_true(clicked, direction.name());
        if !occupied && vine_supports(level, default.block(), pos, direction) {
            return Some(with_bool(result, direction.name(), true));
        }
    }
    clicked_vine.then_some(result)
}

fn vine_supports(level: &Level, vine: Block, pos: Pos, direction: Direction) -> bool {
    if can_attach_to(level, direction, pos) {
        return true;
    }
    if !direction.is_horizontal() {
        return false;
    }
    let above = level.block(Direction::Up.relative(pos));
    above.block() == vine && is_true(above, direction.name())
}

pub(super) fn multiface(
    level: &Level,
    default: BlockState,
    context: &PlaceContext,
) -> Option<BlockState> {
    let pos = context.pos();
    let old = level.block(pos);
    context
        .nearest_looking_directions()
        .into_iter()
        .find_map(|direction| {
            let face = direction.name();
            let same = old.block() == default.block();
            if same && is_true(old, face) || !can_attach_to(level, direction, pos) {
                return None;
            }
            let state = if same {
                old
            } else if old.fluid().is_water_source() {
                with_bool(default, WATERLOGGED, true)
            } else {
                default
            };
            Some(with_bool(state, face, true))
        })
}

pub fn has_vacant_face(state: BlockState) -> bool {
    Direction::ALL
        .iter()
        .any(|direction| value(state, direction.name()) == Some("false"))
}

pub(super) fn concrete_powder(
    level: &Level,
    default: BlockState,
    context: &PlaceContext,
) -> BlockState {
    let pos = context.pos();
    solidified_powder(level, default, level.block(pos), pos).unwrap_or(default)
}

pub fn solidified_powder(
    level: &Level,
    powder: BlockState,
    replaced: BlockState,
    pos: [i32; 3],
) -> Option<BlockState> {
    let solidifies =
        replaced.fluid().is_water() || concrete_powder_shape(level, powder, pos) != powder;
    powder
        .block()
        .turns_into()
        .map(Block::default_state)
        .filter(|_| solidifies)
}

pub(super) fn farmland(
    level: &Level,
    default: BlockState,
    context: &PlaceContext,
) -> Result<BlockState, NotPorted> {
    if can_survive(level, default, context.pos())? {
        return Ok(default);
    }
    default
        .block()
        .base_block()
        .map(Block::default_state)
        .ok_or(NotPorted)
}

pub(super) fn leaves(level: &Level, default: BlockState, context: &PlaceContext) -> BlockState {
    let pos = context.pos();
    let state = waterlogged(level, with_bool(default, "persistent", true), pos);
    let mut distance = MAX_DISTANCE;
    for direction in Direction::ALL {
        let neighbour = leaf_distance(level.block(direction.relative(pos))).unwrap_or(MAX_DISTANCE);
        distance = distance.min(neighbour + 1);
        if distance == 1 {
            break;
        }
    }
    with(state, "distance", &distance.to_string())
}
