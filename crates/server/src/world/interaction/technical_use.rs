use std::sync::LazyLock;

use calcite_data::{Block, BlockState};
use calcite_items::{Value, component_id};
use calcite_nbt::Tag;

use super::super::Level;
use super::super::block_entities::ComponentMap;
use super::super::blocks::{Pos, UPDATE_ALL, UPDATE_CLIENTS, named, sound_event};
use super::super::cooking::item_id;
use super::super::game_events::{BLOCK_CHANGE, Context};
use super::super::golem_building::ReleasedGolem;
use super::using::{BlockUse, Hand, Outcome};
use super::{Effect, NotPorted, block_center, cycle, facing};

const LEVEL: &str = "level";
const POSE: &str = "copper_golem_pose";
const AXES: &str = "minecraft:axes";
const HONEYCOMB: &str = "minecraft:honeycomb";
const CUSTOM_NAME: &str = "minecraft:custom_name";

static BECOME_STATUE: LazyLock<u32> =
    LazyLock::new(|| sound_event("minecraft:entity.copper_golem_become_statue"));
static UNAFFECTED_STATUE: LazyLock<Block> =
    LazyLock::new(|| named("minecraft:copper_golem_statue"));

pub fn cycle_light(
    level: &mut Level,
    state: BlockState,
    pos: Pos,
    hand: &Hand,
    effects: &mut Vec<Effect>,
) -> BlockUse {
    if !hand.game_master {
        return BlockUse::Consumed;
    }
    level.set_block(pos, cycle(state, LEVEL), UPDATE_CLIENTS);
    level.drain_events(effects);
    BlockUse::Used(Outcome {
        server_swing: true,
        ..Outcome::default()
    })
}

pub fn clear_moving_piston(level: &mut Level, pos: Pos, effects: &mut Vec<Effect>) -> BlockUse {
    if level.block_entity(pos).is_some() {
        return BlockUse::Pass;
    }
    level.remove_block(pos);
    level.drain_events(effects);
    BlockUse::Consumed
}

pub fn pose_statue(
    level: &mut Level,
    state: BlockState,
    pos: Pos,
    hand: &Hand,
    effects: &mut Vec<Effect>,
) -> BlockUse {
    if hand.holds_tagged(AXES) {
        return BlockUse::Pass;
    }
    update_pose(level, state, pos, hand, effects)
}

pub fn pose_weathering_statue(
    level: &mut Level,
    state: BlockState,
    pos: Pos,
    hand: &Hand,
    effects: &mut Vec<Effect>,
) -> Result<BlockUse, NotPorted> {
    if level.block_entity_mut(pos).is_none() {
        return Ok(BlockUse::Pass);
    }
    if !hand.holds_tagged(AXES) {
        if hand
            .held
            .is_some_and(|stack| stack.item == item_id(HONEYCOMB))
        {
            return Ok(BlockUse::Pass);
        }
        return Ok(update_pose(level, state, pos, hand, effects));
    }
    if state.block() != *UNAFFECTED_STATUE {
        return Ok(BlockUse::Pass);
    }
    let name = level
        .block_entity(pos)
        .and_then(|entity| statue_name(&entity.components));
    let Some(facing) = facing(state) else {
        return Err(NotPorted);
    };
    effects.push(Effect::ReleaseGolem(Box::new(ReleasedGolem {
        pos,
        facing,
        name,
    })));
    level.remove_block(pos);
    level.drain_events(effects);
    Ok(BlockUse::Used(Outcome {
        wears: 1,
        ..Outcome::default()
    }))
}

fn statue_name(components: &ComponentMap) -> Option<Tag> {
    let id = component_id(CUSTOM_NAME)?;
    components
        .iter()
        .find(|(known, _)| *known == id)
        .and_then(|(_, value)| match value {
            Value::Nbt(tag) => Some(tag.clone()),
            _ => None,
        })
}

fn update_pose(
    level: &mut Level,
    state: BlockState,
    pos: Pos,
    hand: &Hand,
    effects: &mut Vec<Effect>,
) -> BlockUse {
    level.play_sound_at(*BECOME_STATUE, block_center(pos), 1.0, 1.0, false);
    level.set_block(pos, cycle(state, POSE), UPDATE_ALL);
    level.block_game_event(BLOCK_CHANGE, pos, Context::of(hand.source, None));
    level.drain_events(effects);
    BlockUse::Used(Outcome::default())
}
