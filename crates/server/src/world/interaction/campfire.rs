use calcite_data::{BlockState, recipes};

use super::super::Level;
use super::super::block_entities::Data;
use super::super::blocks::{Pos, UPDATE_ALL};
use super::super::game_events::{BLOCK_CHANGE, Context, Source};
use super::using::{BlockUse, Hand, Outcome};
use super::{Effect, has_tag, is_true, with_bool};

const CAMPFIRES: &str = "minecraft:campfires";
const CAMPFIRE_INPUT: &str = "minecraft:campfire_input";
const DOUSES_CAMPFIRES: &str = "minecraft:douses_campfires";
const INTERACT_WITH_CAMPFIRE: &str = "minecraft:interact_with_campfire";
const LIT: &str = "lit";
const DOUSE_EVENT: i32 = 1009;
const SHOVEL_WEAR: i32 = 1;

pub fn is_lit_campfire(state: BlockState) -> bool {
    has_tag(state, CAMPFIRES) && is_true(state, LIT)
}

impl Level {
    pub fn douse_campfire(&mut self, pos: Pos, state: BlockState, source: Option<Source>) {
        self.level_event(DOUSE_EVENT, pos, 0);
        self.block_game_event(BLOCK_CHANGE, pos, Context::of(source, None));
        self.set_block(pos, with_bool(state, LIT, false), UPDATE_ALL);
    }
}

pub fn use_campfire(
    level: &mut Level,
    state: BlockState,
    pos: Pos,
    hand: &Hand,
    effects: &mut Vec<Effect>,
) -> BlockUse {
    let campfire = matches!(
        level.block_entity(pos).map(|entity| &entity.data),
        Some(Data::Campfire(_))
    );
    if let Some(food) = hand.held.filter(|stack| {
        campfire
            && recipes()
                .property_set(CAMPFIRE_INPUT)
                .binary_search(&stack.item)
                .is_ok()
    }) {
        if !level.place_food(pos, food, hand.source) {
            return BlockUse::Consumed;
        }
        level.drain_events(effects);
        return BlockUse::Used(Outcome {
            stat: Some(INTERACT_WITH_CAMPFIRE),
            consumes_held: true,
            server_swing: true,
            ..Outcome::default()
        });
    }
    if !hand.holds_tagged(DOUSES_CAMPFIRES) || !is_true(state, LIT) {
        return BlockUse::TryEmptyHand;
    }
    level.douse_campfire(pos, state, hand.source);
    level.drain_events(effects);
    BlockUse::Used(Outcome {
        wears: SHOVEL_WEAR,
        ..Outcome::default()
    })
}
