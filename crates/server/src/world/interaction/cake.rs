use std::collections::HashMap;
use std::sync::LazyLock;

use calcite_data::{Block, BlockState, UseRule, item_interaction, registry};

use super::super::Level;
use super::super::blocks::{Pos, UPDATE_ALL, named, sound_event};
use super::super::game_events::{BLOCK_CHANGE, BLOCK_DESTROY, Context};
use super::using::{BlockUse, Hand, Outcome};
use super::{Effect, is_true, value, with};

const BITES: &str = "bites";
const EAT: &str = "minecraft:eat";
const LIT: &str = "lit";
const LAST_BITE: i32 = 6;
const NUTRITION: i32 = 2;
const SATURATION: f32 = 0.1;
const CANDLE_LINE: f64 = 0.5;
const CANDLES: &str = "minecraft:candles";
const EAT_CAKE_SLICE: &str = "minecraft:eat_cake_slice";
const ITEMS: &str = "minecraft:item";
const LIGHTERS: [&str; 2] = ["minecraft:flint_and_steel", "minecraft:fire_charge"];

static CAKE: LazyLock<Block> = LazyLock::new(|| named("minecraft:cake"));
static ADD_CANDLE: LazyLock<u32> = LazyLock::new(|| sound_event("minecraft:block.cake.add_candle"));
static CANDLE_CAKES: LazyLock<HashMap<Block, Block>> = LazyLock::new(|| {
    (0u16..)
        .map_while(Block::from_id)
        .filter(|block| block.use_rule() == UseRule::CandleCake)
        .filter_map(|cake| Some((cake.turns_into()?, cake)))
        .collect()
});
static LIGHTER_ITEMS: LazyLock<Vec<u32>> = LazyLock::new(|| {
    LIGHTERS
        .iter()
        .filter_map(|name| {
            registry(ITEMS)?
                .id_of(name)
                .and_then(|id| u32::try_from(id).ok())
        })
        .collect()
});

fn bites(state: BlockState) -> i32 {
    value(state, BITES)
        .and_then(|bites| bites.parse().ok())
        .unwrap_or(0)
}

pub fn add_candle(
    level: &mut Level,
    state: BlockState,
    pos: Pos,
    hand: &Hand,
    effects: &mut Vec<Effect>,
) -> BlockUse {
    let Some(stack) = hand
        .held
        .filter(|_| hand.holds_tagged(CANDLES) && bites(state) == 0)
    else {
        return BlockUse::TryEmptyHand;
    };
    let candle = u16::try_from(item_interaction(stack.item).block)
        .ok()
        .and_then(Block::from_id);
    let Some(&cake) = candle.and_then(|candle| CANDLE_CAKES.get(&candle)) else {
        return BlockUse::TryEmptyHand;
    };
    level.play_sound(*ADD_CANDLE, pos, 1.0, 1.0);
    level.set_block(pos, cake.default_state(), UPDATE_ALL);
    level.block_game_event(BLOCK_CHANGE, pos, Context::of(hand.source, None));
    level.drain_events(effects);
    BlockUse::Used(Outcome {
        item_used: Some(stack.item),
        consumes_held: true,
        ..Outcome::default()
    })
}

pub fn eat_cake(
    level: &mut Level,
    state: BlockState,
    pos: Pos,
    hand: &Hand,
    effects: &mut Vec<Effect>,
) -> BlockUse {
    if !hand.can_eat {
        return BlockUse::Pass;
    }
    let bitten = bites(state);
    level.block_game_event(EAT, pos, Context::of(hand.source, None));
    if bitten < LAST_BITE {
        level.set_block(
            pos,
            with(state, BITES, &(bitten + 1).to_string()),
            UPDATE_ALL,
        );
    } else {
        level.remove_block(pos);
        level.block_game_event(BLOCK_DESTROY, pos, Context::of(hand.source, None));
    }
    level.drain_events(effects);
    BlockUse::Used(Outcome {
        stat: Some(EAT_CAKE_SLICE),
        eats: Some((NUTRITION, SATURATION)),
        ..Outcome::default()
    })
}

pub fn eat_candle_cake(
    level: &mut Level,
    state: BlockState,
    pos: Pos,
    hand: &Hand,
    effects: &mut Vec<Effect>,
) -> BlockUse {
    let eaten = eat_cake(level, CAKE.default_state(), pos, hand, effects);
    if let BlockUse::Used(_) = eaten {
        level.drop_resources(state, pos);
        level.drain_events(effects);
    }
    eaten
}

pub fn snuff_candle(
    level: &mut Level,
    state: BlockState,
    pos: Pos,
    hand: &Hand,
    effects: &mut Vec<Effect>,
) -> BlockUse {
    if !hand.is_empty() || !hand.may_build || !is_true(state, LIT) {
        return BlockUse::TryEmptyHand;
    }
    extinguish(level, state, pos, hand, effects)
}

pub fn snuff_candle_cake(
    level: &mut Level,
    state: BlockState,
    pos: Pos,
    hand: &Hand,
    effects: &mut Vec<Effect>,
) -> BlockUse {
    if hand
        .held
        .is_some_and(|stack| LIGHTER_ITEMS.contains(&stack.item))
    {
        return BlockUse::Pass;
    }
    if hand.hit_height > CANDLE_LINE && hand.is_empty() && is_true(state, LIT) {
        return extinguish(level, state, pos, hand, effects);
    }
    BlockUse::TryEmptyHand
}

fn extinguish(
    level: &mut Level,
    state: BlockState,
    pos: Pos,
    hand: &Hand,
    effects: &mut Vec<Effect>,
) -> BlockUse {
    level.extinguish_candle(pos, state, hand.source);
    level.drain_events(effects);
    BlockUse::Used(Outcome::default())
}
