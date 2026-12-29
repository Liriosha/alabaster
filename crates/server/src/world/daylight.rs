use calcite_data::BlockState;
use calcite_java::mth::{DEG_TO_RAD, cos};
use calcite_java::round_float;
use calcite_lighting::LightLayer;

use super::Level;
use super::blocks::{Pos, UPDATE_ALL, UPDATE_CLIENTS};
use super::game_events::{BLOCK_CHANGE, Context};
use super::interaction::{BlockUse, Effect, Hand, Outcome, cycle, is_true, value, with};

const POWER: &str = "power";
const INVERTED: &str = "inverted";
const MAX_SIGNAL: i32 = 15;
const UPDATE_INTERVAL: i64 = 20;
const HALF_TURN: f32 = std::f64::consts::PI as f32;
const FULL_TURN: f32 = (std::f64::consts::PI * 2.0) as f32;
const DUSK_PULL: f32 = 0.2;

impl Level {
    fn update_daylight_signal(&mut self, state: BlockState, pos: Pos) {
        let mut target = (self.brightness(LightLayer::Sky, pos) - self.sky_darken).max(0);
        let mut angle = self
            .block_attribute(calcite_data::env_ids::SUN_ANGLE, pos)
            .float()
            * DEG_TO_RAD;
        if is_true(state, INVERTED) {
            target = MAX_SIGNAL - target;
        } else if target > 0 {
            let offset = if angle < HALF_TURN { 0.0 } else { FULL_TURN };
            angle += (offset - angle) * DUSK_PULL;
            target = round_float(target as f32 * cos(f64::from(angle)));
        }
        let target = target.clamp(0, MAX_SIGNAL);
        if value(state, POWER).and_then(|power| power.parse().ok()) != Some(target) {
            self.set_block(pos, with(state, POWER, &target.to_string()), UPDATE_ALL);
        }
    }

    pub(in crate::world) fn tick_daylight_detector(&mut self, pos: Pos) {
        if !self.dimension_type.has_skylight || self.game_time() % UPDATE_INTERVAL != 0 {
            return;
        }
        let state = self.block(pos);
        self.update_daylight_signal(state, pos);
    }
}

pub fn invert_daylight_detector(
    level: &mut Level,
    state: BlockState,
    pos: Pos,
    hand: &Hand,
    effects: &mut Vec<Effect>,
) -> BlockUse {
    if !hand.may_build {
        return BlockUse::Pass;
    }
    let inverted = cycle(state, INVERTED);
    level.set_block(pos, inverted, UPDATE_CLIENTS);
    level.block_game_event(BLOCK_CHANGE, pos, Context::of(hand.source, Some(inverted)));
    level.update_daylight_signal(inverted, pos);
    level.drain_events(effects);
    BlockUse::Used(Outcome::default())
}
