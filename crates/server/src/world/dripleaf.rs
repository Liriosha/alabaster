use std::sync::LazyLock;

use calcite_data::BlockState;
use calcite_random::RandomSource;

use super::Level;
use super::blocks::{Pos, UPDATE_CLIENTS, sound_event};
use super::game_events::{BLOCK_CHANGE, Context};
use super::interaction::{value, with};

const TILT: &str = "tilt";
pub const NONE: &str = "none";
const UNSTABLE: &str = "unstable";
const PARTIAL: &str = "partial";
pub const FULL: &str = "full";
const STEP_TICKS: i32 = 10;
const FULL_TICKS: i32 = 100;
const PITCH_MIN: f32 = 0.8;
const PITCH_MAX: f32 = 1.2;

static TILT_DOWN: LazyLock<u32> =
    LazyLock::new(|| sound_event("minecraft:block.big_dripleaf.tilt_down"));
static TILT_UP: LazyLock<u32> =
    LazyLock::new(|| sound_event("minecraft:block.big_dripleaf.tilt_up"));

fn delay_until_next(tilt: &str) -> Option<i32> {
    match tilt {
        UNSTABLE | PARTIAL => Some(STEP_TICKS),
        FULL => Some(FULL_TICKS),
        _ => None,
    }
}

fn causes_vibration(tilt: &str) -> bool {
    tilt != UNSTABLE
}

impl Level {
    pub(in crate::world) fn dripleaf_tick(&mut self, state: BlockState, pos: Pos) {
        if self.has_neighbor_signal(pos) {
            self.reset_tilt(state, pos);
            return;
        }
        match value(state, TILT) {
            Some(UNSTABLE) => self.tilt_dripleaf(state, pos, PARTIAL, true),
            Some(PARTIAL) => self.tilt_dripleaf(state, pos, FULL, true),
            Some(FULL) => self.reset_tilt(state, pos),
            _ => {}
        }
    }

    pub fn tilt_dripleaf_under_entity(&mut self, state: BlockState, pos: Pos) {
        if self.block(pos) == state
            && value(state, TILT) == Some(NONE)
            && !self.has_neighbor_signal(pos)
        {
            self.tilt_dripleaf(state, pos, UNSTABLE, false);
        }
    }

    pub(in crate::world) fn dripleaf_neighbor_changed(&mut self, state: BlockState, pos: Pos) {
        if self.has_neighbor_signal(pos) {
            self.reset_tilt(state, pos);
        }
    }

    pub(in crate::world) fn tilt_dripleaf(
        &mut self,
        state: BlockState,
        pos: Pos,
        tilt: &'static str,
        sound: bool,
    ) {
        self.set_tilt(state, pos, tilt);
        if sound {
            self.play_tilt_sound(pos, *TILT_DOWN);
        }
        if let Some(delay) = delay_until_next(tilt) {
            self.schedule_tick(pos, state.block(), delay);
        }
    }

    fn reset_tilt(&mut self, state: BlockState, pos: Pos) {
        self.set_tilt(state, pos, NONE);
        if value(state, TILT) != Some(NONE) {
            self.play_tilt_sound(pos, *TILT_UP);
        }
    }

    fn set_tilt(&mut self, state: BlockState, pos: Pos, tilt: &str) {
        let previous = value(state, TILT);
        self.set_block(pos, with(state, TILT, tilt), UPDATE_CLIENTS);
        if causes_vibration(tilt) && previous != Some(tilt) {
            self.block_game_event(BLOCK_CHANGE, pos, Context::default());
        }
    }

    fn play_tilt_sound(&mut self, pos: Pos, sound: u32) {
        let pitch = self.random.next_float() * (PITCH_MAX - PITCH_MIN) + PITCH_MIN;
        self.play_sound(sound, pos, 1.0, pitch);
    }
}
