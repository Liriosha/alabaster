use std::collections::HashMap;
use std::sync::LazyLock;

use calcite_data::{Block, BlockState, UseRule, item_interaction};
use calcite_items::{ItemStack, Patch};

use super::super::Level;
use super::super::blocks::{Pos, UPDATE_ALL, named};
use super::super::game_events::{BLOCK_CHANGE, Context, Source};
use super::Effect;
use super::using::{BlockUse, Hand, Outcome};

const POT_FLOWER: &str = "minecraft:pot_flower";

static FLOWER_POT: LazyLock<Block> = LazyLock::new(|| named("minecraft:flower_pot"));
static POTTED_BY_CONTENT: LazyLock<HashMap<Block, Block>> = LazyLock::new(|| {
    (0u16..)
        .map_while(Block::from_id)
        .filter(|block| block.use_rule() == UseRule::FlowerPot)
        .filter_map(|pot| Some((pot.turns_into()?, pot)))
        .filter(|(plant, _)| !plant.default_state().is_air())
        .collect()
});

fn content(state: BlockState) -> Option<Block> {
    state
        .block()
        .turns_into()
        .filter(|plant| !plant.default_state().is_air())
}

pub fn pot_plant(
    level: &mut Level,
    state: BlockState,
    pos: Pos,
    hand: &Hand,
    effects: &mut Vec<Effect>,
) -> BlockUse {
    let plant = hand
        .held
        .and_then(|stack| u16::try_from(item_interaction(stack.item).block).ok())
        .and_then(Block::from_id);
    let Some(&potted) = plant.and_then(|plant| POTTED_BY_CONTENT.get(&plant)) else {
        return BlockUse::TryEmptyHand;
    };
    if content(state).is_some() {
        return BlockUse::Consumed;
    }
    level.set_block(pos, potted.default_state(), UPDATE_ALL);
    level.block_game_event(BLOCK_CHANGE, pos, Context::of(hand.source, None));
    level.drain_events(effects);
    BlockUse::Used(Outcome {
        stat: Some(POT_FLOWER),
        consumes_held: true,
        ..Outcome::default()
    })
}

pub fn take_plant(
    level: &mut Level,
    state: BlockState,
    pos: Pos,
    source: Option<Source>,
    effects: &mut Vec<Effect>,
) -> BlockUse {
    let Some(plant) = content(state) else {
        return BlockUse::Consumed;
    };
    let given = ItemStack::new(plant.item(), 1, Patch::default());
    level.set_block(pos, FLOWER_POT.default_state(), UPDATE_ALL);
    level.block_game_event(BLOCK_CHANGE, pos, Context::of(source, None));
    level.drain_events(effects);
    BlockUse::Used(Outcome {
        gives: Some(given),
        ..Outcome::default()
    })
}
