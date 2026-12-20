use calcite_data::{BlockState, Direction};

use super::Level;
use super::blocks::{Pos, UPDATE_ALL};
use super::interaction::{Effect, with_bool};

const WATERLOGGED: &str = "waterlogged";
const HURT_PER_DISTANCE: f32 = 2.0;
const HURT_MAX: i32 = 40;

#[derive(Clone, Copy, Debug)]
pub struct Fall {
    pub pos: Pos,
    pub state: BlockState,
    pub hurts: Option<(f32, i32)>,
    pub drops: bool,
}

pub fn is_free(state: BlockState) -> bool {
    state.is_air() || state.is_fire() || state.is_liquid() || state.block().is_replaceable()
}

impl Level {
    pub(in crate::world) fn schedule_fall(&mut self, state: BlockState, pos: Pos) {
        if let Some(delay) = state.block().fall_delay() {
            self.schedule_tick(pos, state.block(), delay);
        }
    }

    pub(in crate::world) fn falling_tick(&mut self, state: BlockState, pos: Pos) {
        if is_free(self.block(Direction::Down.relative(pos))) && pos[1] >= self.min_y() {
            let hurts = state
                .block()
                .hurts_when_falling()
                .then_some((HURT_PER_DISTANCE, HURT_MAX));
            self.fall(state, pos, hurts, true);
        }
    }

    pub fn fall(&mut self, state: BlockState, pos: Pos, hurts: Option<(f32, i32)>, drops: bool) {
        let falling = if state.block().property(WATERLOGGED).is_some() {
            with_bool(state, WATERLOGGED, false)
        } else {
            state
        };
        self.queue_effect(Effect::Fall(Fall {
            pos,
            state: falling,
            hurts,
            drops,
        }));
        self.set_block(pos, state.fluid_block(), UPDATE_ALL);
    }
}
