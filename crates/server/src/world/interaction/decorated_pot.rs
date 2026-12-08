use std::sync::LazyLock;

use calcite_data::BlockState;

use super::super::Level;
use super::super::block_entities::{Data, DecoratedPot};
use super::super::blocks::{Pos, sound_event};
use super::super::game_events::{BLOCK_CHANGE, Context, Source};
use super::using::{BlockUse, Hand, Outcome};
use super::{Effect, NotPorted, ParticleEffect};

const WOBBLE_EVENT: u8 = 1;
const POSITIVE: u8 = 0;
const NEGATIVE: u8 = 1;
const WOBBLE_STYLES: u8 = 2;
const PLUME_HEIGHT: f64 = 1.2;
const PLUME_COUNT: i32 = 7;
const BASE_PITCH: f32 = 0.7;
const PITCH_BEND: f32 = 0.5;

static INSERT: LazyLock<u32> =
    LazyLock::new(|| sound_event("minecraft:block.decorated_pot.insert"));
static INSERT_FAIL: LazyLock<u32> =
    LazyLock::new(|| sound_event("minecraft:block.decorated_pot.insert_fail"));
static DUST_PLUME: LazyLock<i32> =
    LazyLock::new(|| calcite_data::particle_id("minecraft:dust_plume"));

impl Level {
    fn pot_mut(&mut self, pos: Pos) -> Option<&mut DecoratedPot> {
        match &mut self.block_entity_mut(pos)?.data {
            Data::Pot(pot) => Some(pot),
            _ => None,
        }
    }

    pub(in crate::world) fn pot_triggered(&self, pos: Pos, b0: u8, b1: u8) -> bool {
        matches!(
            self.block_entity(pos).map(|entity| &entity.data),
            Some(Data::Pot(_))
        ) && b0 == WOBBLE_EVENT
            && b1 < WOBBLE_STYLES
    }
}

pub fn fill_pot(
    level: &mut Level,
    state: BlockState,
    pos: Pos,
    hand: &Hand,
    effects: &mut Vec<Effect>,
) -> Result<BlockUse, NotPorted> {
    level.unpack_loot(pos, None);
    let Some(pot) = level.pot_mut(pos) else {
        return Ok(BlockUse::Pass);
    };
    let Some(held) = hand.held.filter(|held| !held.is_empty()) else {
        return Ok(BlockUse::TryEmptyHand);
    };
    let fits = match pot.item().filter(|item| !item.is_empty()) {
        None => true,
        Some(item) => {
            item.item == held.item
                && item.patch.same_entries(&held.patch)
                && item.count < item.max_stack_size()
        }
    };
    if !fits {
        return Ok(BlockUse::TryEmptyHand);
    }
    level.block_event(pos, state.block(), WOBBLE_EVENT, POSITIVE);
    let Some(pot) = level.pot_mut(pos) else {
        return Ok(BlockUse::Pass);
    };
    let stored = match pot.contents.items[0]
        .as_mut()
        .filter(|item| !item.is_empty())
    {
        Some(item) => {
            item.count += 1;
            item.clone()
        }
        None => {
            let inserted = held.transmute_copy(held.item, 1);
            pot.contents.items[0] = Some(inserted.clone());
            inserted
        }
    };
    let bend = stored.count as f32 / stored.max_stack_size() as f32;
    level.play_sound(*INSERT, pos, 1.0, BASE_PITCH + PITCH_BEND * bend);
    let [x, y, z] = pos.map(f64::from);
    level.queue_effect(Effect::Particle(ParticleEffect {
        kind: *DUST_PLUME,
        position: [x + 0.5, y + PLUME_HEIGHT, z + 0.5],
        spread: [0.0; 3],
        speed: 0.0,
        count: PLUME_COUNT,
    }));
    level.block_entity_changed(pos);
    level.block_game_event(BLOCK_CHANGE, pos, Context::of(hand.source, None));
    level.drain_events(effects);
    Ok(BlockUse::Used(Outcome {
        item_used: Some(held.item),
        consumes_held: true,
        ..Outcome::default()
    }))
}

pub fn tap_pot(
    level: &mut Level,
    state: BlockState,
    pos: Pos,
    source: Option<Source>,
    effects: &mut Vec<Effect>,
) -> BlockUse {
    if level.pot_mut(pos).is_none() {
        return BlockUse::Pass;
    }
    level.play_sound(*INSERT_FAIL, pos, 1.0, 1.0);
    level.block_event(pos, state.block(), WOBBLE_EVENT, NEGATIVE);
    level.block_game_event(BLOCK_CHANGE, pos, Context::of(source, None));
    level.drain_events(effects);
    BlockUse::Used(Outcome::default())
}
