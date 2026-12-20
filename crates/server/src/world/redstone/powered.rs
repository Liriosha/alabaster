use std::sync::LazyLock;

use calcite_data::{Block, BlockState, Direction};
use calcite_random::RandomSource;

use super::super::Level;
use super::super::blocks::{Pos, UPDATE_ALL, UPDATE_CLIENTS, sound_event};
use super::super::game_events::Context;
use super::super::interaction::open_event;
use super::{POWERED, is_true, value, with_bool, with_powered};

const LIT: &str = "lit";
const LAMP_OFF_DELAY: i32 = 4;
const OPEN: &str = "open";
const HALF: &str = "half";
const LOWER: &str = "lower";
const TRIGGERED: &str = "triggered";
const DISPENSE_DELAY: i32 = 4;
const OPEN_VOLUME: f32 = 1.0;
const PITCH_SPREAD: f32 = 0.1;
const PITCH_BASE: f32 = 0.9;

static BULB_ON: LazyLock<u32> =
    LazyLock::new(|| sound_event("minecraft:block.copper_bulb.turn_on"));
static BULB_OFF: LazyLock<u32> =
    LazyLock::new(|| sound_event("minecraft:block.copper_bulb.turn_off"));

impl Level {
    pub(super) fn copper_bulb_check(&mut self, state: BlockState, pos: Pos) {
        let signal = self.has_neighbor_signal(pos);
        if signal == is_true(state, POWERED) {
            return;
        }
        let mut changed = state;
        if !is_true(state, POWERED) {
            changed = with_bool(state, LIT, !is_true(state, LIT));
            self.play_sound(
                if is_true(changed, LIT) {
                    *BULB_ON
                } else {
                    *BULB_OFF
                },
                pos,
                1.0,
                1.0,
            );
        }
        self.set_block(pos, with_powered(changed, signal), UPDATE_ALL);
    }

    pub(super) fn skull_neighbor_changed(&mut self, state: BlockState, pos: Pos) {
        let signal = self.has_neighbor_signal(pos);
        if signal != is_true(state, POWERED) {
            self.set_block(pos, with_powered(state, signal), UPDATE_CLIENTS);
        }
    }

    pub(super) fn lamp_neighbor_changed(&mut self, state: BlockState, pos: Pos) {
        let lit = is_true(state, LIT);
        if lit == self.has_neighbor_signal(pos) {
            return;
        }
        if lit {
            self.schedule_tick(pos, state.block(), LAMP_OFF_DELAY);
        } else {
            self.set_block(pos, with_bool(state, LIT, true), UPDATE_CLIENTS);
        }
    }

    pub(super) fn lamp_tick(&mut self, state: BlockState, pos: Pos) {
        if is_true(state, LIT) && !self.has_neighbor_signal(pos) {
            self.set_block(pos, with_bool(state, LIT, false), UPDATE_CLIENTS);
        }
    }

    pub(super) fn door_neighbor_changed(&mut self, state: BlockState, pos: Pos, source: Block) {
        let other = if value(state, HALF) == Some(LOWER) {
            Direction::Up
        } else {
            Direction::Down
        };
        let signal = self.has_neighbor_signal(pos) || self.has_neighbor_signal(other.relative(pos));
        if source == state.block() || signal == is_true(state, POWERED) {
            return;
        }
        if signal != is_true(state, OPEN) {
            self.open_sound(state.block(), pos, signal);
        }
        self.set_block(
            pos,
            with_bool(with_powered(state, signal), OPEN, signal),
            UPDATE_CLIENTS,
        );
    }

    pub(super) fn trapdoor_neighbor_changed(&mut self, state: BlockState, pos: Pos) {
        let signal = self.has_neighbor_signal(pos);
        if signal == is_true(state, POWERED) {
            return;
        }
        let mut state = state;
        if is_true(state, OPEN) != signal {
            state = with_bool(state, OPEN, signal);
            self.open_sound(state.block(), pos, signal);
        }
        let updated = with_powered(state, signal);
        self.set_block(pos, updated, UPDATE_CLIENTS);
        self.tick_held_water(updated, pos);
    }

    pub(super) fn gate_neighbor_changed(&mut self, state: BlockState, pos: Pos) {
        let signal = self.has_neighbor_signal(pos);
        if signal == is_true(state, POWERED) {
            return;
        }
        self.set_block(
            pos,
            with_bool(with_powered(state, signal), OPEN, signal),
            UPDATE_CLIENTS,
        );
        if is_true(state, OPEN) != signal {
            self.open_sound(state.block(), pos, signal);
        }
    }

    fn open_sound(&mut self, block: Block, pos: Pos, open: bool) {
        if let Some(sounds) = block.open_sounds() {
            let pitch = self.random.next_float() * PITCH_SPREAD + PITCH_BASE;
            let event = if open { sounds.open } else { sounds.close };
            self.play_sound(event, pos, OPEN_VOLUME, pitch);
        }
        self.block_game_event(open_event(open), pos, Context::default());
    }

    pub(super) fn dispenser_neighbor_changed(&mut self, state: BlockState, pos: Pos) {
        let should_trigger =
            self.has_neighbor_signal(pos) || self.has_neighbor_signal(Direction::Up.relative(pos));
        let triggered = is_true(state, TRIGGERED);
        if should_trigger && !triggered {
            self.schedule_tick(pos, state.block(), DISPENSE_DELAY);
            self.set_block(pos, with_bool(state, TRIGGERED, true), UPDATE_CLIENTS);
        } else if !should_trigger && triggered {
            self.set_block(pos, with_bool(state, TRIGGERED, false), UPDATE_CLIENTS);
        }
    }
}
