mod clone;
mod fill;
mod input;
mod parser;
mod region;
mod setblock;
mod suggest;

use super::Ctx;
use super::arguments::position;
use super::message::{CommandError, failure};
use crate::game::Game;
use crate::world::Level;
use crate::world::blocks::{
    Pos, UPDATE_CLIENTS, UPDATE_LIMIT, UPDATE_SKIP_ALL_SIDE_EFFECTS,
    UPDATE_SKIP_BLOCK_ENTITY_SIDE_EFFECTS,
};

pub use clone::executors as clone_executors;
pub use fill::executors as fill_executors;
pub use parser::{BlockInput, BlockPredicate, parse_block_input, parse_block_predicate};
pub use region::{Region, offset, region_too_large};
pub use setblock::EXECUTORS;
pub use suggest::suggest_block;

const POS: &str = "pos";
const BLOCK: &str = "block";
const FILTER: &str = "filter";
const UNLOADED: &str = "argument.pos.unloaded";
const OUT_OF_WORLD: &str = "argument.pos.outofworld";

pub fn loaded_block_pos(
    game: &Game,
    context: &Ctx,
    level: usize,
    name: &str,
) -> Result<Pos, CommandError> {
    let pos = position(context, name).block_pos(&context.source);
    let level = &game.shared.world.levels[level];
    if !level.has_chunk_at(pos) {
        return Err(unloaded());
    }
    if !level.is_in_world_bounds(pos) {
        return Err(failure(OUT_OF_WORLD, Vec::new()));
    }
    Ok(pos)
}

pub fn unloaded() -> CommandError {
    failure(UNLOADED, Vec::new())
}

fn destroy_block(level: &mut Level, pos: Pos) -> bool {
    level.destroy_block(pos, true, UPDATE_LIMIT)
}

fn place_flags(strict: bool) -> u32 {
    UPDATE_CLIENTS
        | if strict {
            UPDATE_SKIP_ALL_SIDE_EFFECTS
        } else {
            UPDATE_SKIP_BLOCK_ENTITY_SIDE_EFFECTS
        }
}
