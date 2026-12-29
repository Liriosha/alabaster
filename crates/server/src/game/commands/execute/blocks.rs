use std::rc::Rc;

use calcite_data::BlockState;
use calcite_nbt::Tag;

use super::super::Ctx;
use super::super::arguments::block_predicate;
use super::super::blocks::{Region, loaded_block_pos, offset, region_too_large};
use super::super::message::{CommandError, failure};
use super::super::source::Sources;
use super::conditions::{Condition, Conditions, FAIL, FAIL_COUNT, PASS, PASS_COUNT, POS};
use crate::game::Game;
use crate::game::text::Text;
use crate::world::block_entities;

const BLOCK: &str = "block";
const START: &str = "start";
const END: &str = "end";
const DESTINATION: &str = "destination";
const MAX_TEST_AREA: i32 = 32768;
const TOO_BIG: &str = "commands.execute.blocks.toobig";

pub struct BlockMatches;

impl Condition for BlockMatches {
    const COUNTED: bool = false;

    fn count(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
        let level = context.source.level;
        let pos = loaded_block_pos(game, context, level, POS)?;
        Ok(i32::from(
            block_predicate(context, BLOCK).test(&game.shared.world.levels[level], pos),
        ))
    }
}

pub fn add(conditions: &mut Conditions) {
    conditions.add::<BlockMatches>("block pos block");
    add_regions::<false>(conditions, "all");
    add_regions::<true>(conditions, "masked");
}

fn add_regions<const SKIP_AIR: bool>(conditions: &mut Conditions, mode: &str) {
    let path = format!("blocks start end destination {mode}");
    conditions
        .executors
        .push((format!("execute if {path}"), check_if::<SKIP_AIR>));
    conditions
        .executors
        .push((format!("execute unless {path}"), check_unless::<SKIP_AIR>));
    conditions
        .modifiers
        .push((format!("execute if {path}"), keep::<SKIP_AIR, true>));
    conditions
        .modifiers
        .push((format!("execute unless {path}"), keep::<SKIP_AIR, false>));
}

fn check_regions(
    game: &mut Game,
    context: &Ctx,
    skip_air: bool,
) -> Result<Option<i32>, CommandError> {
    let level_index = context.source.level;
    let start = loaded_block_pos(game, context, level_index, START)?;
    let end = loaded_block_pos(game, context, level_index, END)?;
    let destination = loaded_block_pos(game, context, level_index, DESTINATION)?;
    let from = Region::from_corners(start, end);
    let to = Region::from_corners(destination, offset(destination, from.length()));
    let shift = [0, 1, 2].map(|axis| to.min[axis].wrapping_sub(from.min[axis]));
    let area = from.area();
    if area > i64::from(MAX_TEST_AREA) {
        return Err(region_too_large(TOO_BIG, MAX_TEST_AREA, area));
    }
    let level = &mut game.shared.world.levels[level_index];
    let air = BlockState::AIR.block();
    let mut count = 0;
    for pos in from.positions() {
        level.load_chunk_at(pos);
        let source = level.block(pos);
        if skip_air && source.block() == air {
            continue;
        }
        let destination = offset(pos, shift);
        level.load_chunk_at(destination);
        if source != level.block(destination) {
            return Ok(None);
        }
        if let Some(entity) = level.block_entity(pos) {
            let Some(other) = level.block_entity(destination) else {
                return Ok(None);
            };
            if other.kind != entity.kind
                || !block_entities::components::same(&other.components, &entity.components)
                || other.save_custom_only() != entity.save_custom_only()
            {
                return Ok(None);
            }
        }
        count += 1;
    }
    Ok(Some(count))
}

fn check_if<const SKIP_AIR: bool>(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    let Some(count) = check_regions(game, context, SKIP_AIR)? else {
        return Err(failure(FAIL, Vec::new()));
    };
    let message = Text::translatable(PASS_COUNT, vec![Tag::Int(count)]);
    game.send_success(&context.source, || message.into_tag(), false);
    Ok(count)
}

fn check_unless<const SKIP_AIR: bool>(game: &mut Game, context: &Ctx) -> Result<i32, CommandError> {
    if let Some(count) = check_regions(game, context, SKIP_AIR)? {
        return Err(failure(FAIL_COUNT, vec![Tag::Int(count)]));
    }
    game.send_success(
        &context.source,
        || Text::translatable(PASS, Vec::new()).into_tag(),
        false,
    );
    Ok(1)
}

fn keep<const SKIP_AIR: bool, const EXPECTED: bool>(
    game: &mut Game,
    context: &Ctx,
) -> Result<Sources, CommandError> {
    let passed = check_regions(game, context, SKIP_AIR)?.is_some();
    Ok(if passed == EXPECTED {
        smallvec::smallvec![Rc::clone(&context.source)]
    } else {
        Sources::new()
    })
}
