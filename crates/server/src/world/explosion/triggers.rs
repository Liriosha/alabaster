use calcite_data::{BlockState, ExplosionRule, ExplosionTrigger};
use calcite_random::RandomSource;

use crate::world::Level;
use crate::world::blocks::{Pos, UPDATE_ALL, UPDATE_CLIENTS};
use crate::world::game_events::Context;
use crate::world::interaction::{is_true, open_event, value, with_bool};

const LIT: &str = "lit";
const POWERED: &str = "powered";
const OPEN: &str = "open";
const HALF: &str = "half";
const LOWER: &str = "lower";
const UPDATE_IMMEDIATE: u32 = 8;
const PITCH_SPREAD: f32 = 0.1;
const PITCH_BASE: f32 = 0.9;

impl Level {
    pub(super) fn trigger_by_explosion(&mut self, pos: Pos, state: BlockState) {
        let ExplosionRule::Triggered(trigger) = state.block().explosion_rule() else {
            return;
        };
        match trigger {
            ExplosionTrigger::Candle => self.extinguish_by_explosion(pos, state),
            ExplosionTrigger::Bell => {
                self.ring_bell(pos, None, None);
            }
            ExplosionTrigger::Button => self.press_by_explosion(pos, state),
            ExplosionTrigger::Lever => self.pull_lever(state, pos),
            ExplosionTrigger::Door => self.open_door_by_explosion(pos, state),
            ExplosionTrigger::TrapDoor => self.toggle_trapdoor_by_explosion(pos, state),
            ExplosionTrigger::FenceGate => self.swing_gate_by_explosion(pos, state),
        }
    }

    fn extinguish_by_explosion(&mut self, pos: Pos, state: BlockState) {
        if !is_true(state, LIT) {
            return;
        }
        self.extinguish_candle(pos, state, None);
    }

    fn press_by_explosion(&mut self, pos: Pos, state: BlockState) {
        if !is_true(state, POWERED) {
            self.press_button(state, pos, None);
        }
    }

    fn open_door_by_explosion(&mut self, pos: Pos, state: BlockState) {
        let Some(sounds) = state.block().open_sounds() else {
            return;
        };
        if value(state, HALF) != Some(LOWER) || !sounds.by_wind || is_true(state, POWERED) {
            return;
        }
        let open = !is_true(state, OPEN);
        self.set_block(
            pos,
            with_bool(state, OPEN, open),
            UPDATE_CLIENTS | UPDATE_IMMEDIATE,
        );
        self.play_open_sound(pos, if open { sounds.open } else { sounds.close });
        self.block_game_event(open_event(open), pos, Context::default());
    }

    fn toggle_trapdoor_by_explosion(&mut self, pos: Pos, state: BlockState) {
        let Some(sounds) = state.block().open_sounds() else {
            return;
        };
        if !sounds.by_wind || is_true(state, POWERED) {
            return;
        }
        let open = !is_true(state, OPEN);
        let toggled = with_bool(state, OPEN, open);
        self.set_block(pos, toggled, UPDATE_CLIENTS);
        self.tick_held_water(toggled, pos);
        self.play_open_sound(pos, if open { sounds.open } else { sounds.close });
        self.block_game_event(open_event(open), pos, Context::default());
    }

    fn swing_gate_by_explosion(&mut self, pos: Pos, state: BlockState) {
        let Some(sounds) = state.block().open_sounds() else {
            return;
        };
        if is_true(state, POWERED) {
            return;
        }
        let open = !is_true(state, OPEN);
        self.set_block(pos, with_bool(state, OPEN, open), UPDATE_ALL);
        self.play_open_sound(pos, if open { sounds.open } else { sounds.close });
        self.block_game_event(open_event(open), pos, Context::of(None, Some(state)));
    }

    fn play_open_sound(&mut self, pos: Pos, event: u32) {
        let pitch = self.random.next_float() * PITCH_SPREAD + PITCH_BASE;
        self.play_sound(event, pos, 1.0, pitch);
    }
}
