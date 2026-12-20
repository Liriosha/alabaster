use std::sync::LazyLock;

use calcite_data::BlockState;

use super::Level;
use super::blocks::{Pos, UPDATE_ALL_IMMEDIATE, sound_event};
use super::game_events::{BLOCK_CHANGE, Context, Source};
use super::interaction::{has_tag, is_true, with_bool};

const LIT: &str = "lit";
const CANDLES: &str = "minecraft:candles";
const CANDLE_CAKES: &str = "minecraft:candle_cakes";

static EXTINGUISH: LazyLock<u32> =
    LazyLock::new(|| sound_event("minecraft:block.candle.extinguish"));

pub fn is_lit_candle(state: BlockState) -> bool {
    is_true(state, LIT) && (has_tag(state, CANDLES) || has_tag(state, CANDLE_CAKES))
}

impl Level {
    pub fn extinguish_candle(&mut self, pos: Pos, state: BlockState, source: Option<Source>) {
        self.set_block(pos, with_bool(state, LIT, false), UPDATE_ALL_IMMEDIATE);
        self.play_sound(*EXTINGUISH, pos, 1.0, 1.0);
        self.block_game_event(BLOCK_CHANGE, pos, Context::of(source, None));
    }
}
