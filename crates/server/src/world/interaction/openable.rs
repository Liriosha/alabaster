use calcite_data::{BlockState, Direction, UseRule};
use calcite_random::RandomSource;

use super::super::Level;
use super::super::blocks::{Pos, UPDATE_CLIENTS};
use super::super::game_events::{Context, Source};
use super::{Effect, NotPorted, facing, is_true, with, with_bool};

const OPEN: &str = "open";
const BLOCK_OPEN: &str = "minecraft:block_open";
const BLOCK_CLOSE: &str = "minecraft:block_close";
const UPDATE_IMMEDIATE: u32 = 8;
const OPEN_VOLUME: f32 = 1.0;
const PITCH_SPREAD: f32 = 0.1;
const PITCH_BASE: f32 = 0.9;

pub fn toggle(
    level: &mut Level,
    state: BlockState,
    pos: Pos,
    looking: Direction,
    source: Option<Source>,
    effects: &mut Vec<Effect>,
) -> Result<bool, NotPorted> {
    let block = state.block();
    let rule = block.use_rule();
    let sounds = match rule {
        UseRule::Pass => return Ok(false),
        UseRule::Door | UseRule::TrapDoor | UseRule::FenceGate => {
            block.open_sounds().ok_or(NotPorted)?
        }
        _ => return Err(NotPorted),
    };
    if !sounds.by_hand {
        return Ok(false);
    }
    let opened = !is_true(state, OPEN);
    let (updated, flags) = match rule {
        UseRule::Door => (
            with_bool(state, OPEN, opened),
            UPDATE_CLIENTS | UPDATE_IMMEDIATE,
        ),
        UseRule::TrapDoor => (with_bool(state, OPEN, opened), UPDATE_CLIENTS),
        _ => (
            gate_state(state, opened, looking)?,
            UPDATE_CLIENTS | UPDATE_IMMEDIATE,
        ),
    };
    level.set_block(pos, updated, flags);
    if rule == UseRule::TrapDoor {
        level.tick_held_water(updated, pos);
    }
    level.drain_events(effects);
    let pitch = level.random.next_float() * PITCH_SPREAD + PITCH_BASE;
    let event = if opened { sounds.open } else { sounds.close };
    effects.push(level.sound_effect(event, pos, OPEN_VOLUME, pitch));
    level.block_game_event(open_event(opened), pos, Context::of(source, None));
    Ok(true)
}

pub fn open_event(opened: bool) -> &'static str {
    if opened { BLOCK_OPEN } else { BLOCK_CLOSE }
}

fn gate_state(
    state: BlockState,
    opened: bool,
    looking: Direction,
) -> Result<BlockState, NotPorted> {
    if !opened {
        return Ok(with_bool(state, OPEN, false));
    }
    let facing = facing(state).ok_or(NotPorted)?;
    let turned = if facing == looking.opposite() {
        with(state, "facing", looking.name())
    } else {
        state
    };
    Ok(with_bool(turned, OPEN, true))
}

const MOB_DOOR_UPDATE: u32 = 8;
const MOB_DOOR_PITCH_SPREAD: f32 = 0.1;
const MOB_DOOR_PITCH_BASE: f32 = 0.9;

impl Level {
    pub fn set_door_open_by(&mut self, pos: Pos, open: bool, source: Option<Source>) {
        let state = self.block(pos);
        let Some(sounds) = state
            .block()
            .open_sounds()
            .filter(|_| state.block().use_rule() == UseRule::Door)
        else {
            return;
        };
        if is_true(state, "open") == open {
            return;
        }
        self.set_block(
            pos,
            with_bool(state, "open", open),
            UPDATE_CLIENTS | MOB_DOOR_UPDATE,
        );
        let pitch = self.random.next_float() * MOB_DOOR_PITCH_SPREAD + MOB_DOOR_PITCH_BASE;
        self.play_sound(
            if open { sounds.open } else { sounds.close },
            pos,
            1.0,
            pitch,
        );
        self.block_game_event(open_event(open), pos, Context::of(source, None));
    }
}
