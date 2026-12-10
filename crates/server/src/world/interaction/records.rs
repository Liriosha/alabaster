use calcite_data::BlockState;

use super::super::Level;
use super::super::block_entities::song_of;
use super::super::blocks::Pos;
use super::super::game_events::{BLOCK_CHANGE, Context};
use super::super::jukebox::has_record;
use super::Effect;
use super::using::{BlockUse, Hand, Outcome};

const PLAY_RECORD: &str = "minecraft:play_record";

pub fn insert_record(
    level: &mut Level,
    state: BlockState,
    pos: Pos,
    hand: &Hand,
    effects: &mut Vec<Effect>,
) -> BlockUse {
    let Some(stack) = hand
        .held
        .filter(|stack| !has_record(state) && song_of(stack).is_some())
    else {
        return BlockUse::TryEmptyHand;
    };
    level.set_record(pos, Some(stack.transmute_copy(stack.item, 1)));
    level.block_game_event(BLOCK_CHANGE, pos, Context::of(hand.source, Some(state)));
    level.drain_events(effects);
    BlockUse::Used(Outcome {
        stat: Some(PLAY_RECORD),
        consumes_held: true,
        ..Outcome::default()
    })
}

pub fn eject_record(
    level: &mut Level,
    state: BlockState,
    pos: Pos,
    effects: &mut Vec<Effect>,
) -> BlockUse {
    if !has_record(state) || !level.has_jukebox(pos) {
        return BlockUse::Pass;
    }
    level.pop_out_record(pos);
    level.drain_events(effects);
    BlockUse::Used(Outcome::default())
}
