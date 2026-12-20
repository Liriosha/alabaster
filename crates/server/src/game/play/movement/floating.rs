use calcite_protocol::Component;

use super::accepting::SPECTATOR;
use super::{Movement, Situation};
use crate::game::translatable;
use crate::physics::only_air;

const FLOATING_DROP: f64 = -0.031_25;
const FLOATING_REACH: f64 = 0.0625;
const FLOATING_DEPTH: f64 = -0.55;
const BASE_GRAVITY: f64 = 0.08;
const FLYING_TICKS: f64 = 80.0;
const NO_GRAVITY: f32 = 1.0e-5;

impl Movement {
    pub fn end_tick(&mut self, situation: &Situation) -> Option<Component> {
        let rotation = self.body.rotation;
        self.body.snap_to(self.first_good, rotation);
        self.tick_count += 1;
        self.known_move_packets = self.received_move_packets;
        if !self.client_is_floating || situation.sleeping || situation.passenger || situation.dying
        {
            self.client_is_floating = false;
            self.above_ground_ticks = 0;
            return None;
        }
        self.above_ground_ticks += 1;
        let gravity = self.body.gravity(&situation.physique);
        if self.above_ground_ticks > maximum_flying_ticks(gravity) {
            situation.journal.warn(format!(
                "{} was kicked for floating too long!",
                situation.name
            ));
            return Some(translatable("multiplayer.disconnect.flying"));
        }
        None
    }

    pub fn reset_flying_ticks(&mut self) {
        self.above_ground_ticks = 0;
    }

    pub(super) fn floats(
        &self,
        situation: &Situation,
        rise: f64,
        stands_on_something: bool,
    ) -> bool {
        let place = &situation.place;
        rise >= FLOATING_DROP
            && !stands_on_something
            && situation.game_mode != SPECTATOR
            && !situation.allow_flight
            && !situation.may_fly
            && !situation.physique.levitating()
            && !situation.physique.fall_flying()
            && !situation.spinning
            && only_air(
                place.world,
                place.level,
                &self
                    .body
                    .area(place.size)
                    .inflate([FLOATING_REACH; 3])
                    .expand_towards([0.0, FLOATING_DEPTH, 0.0]),
            )
    }
}

pub(in crate::game::play) fn maximum_flying_ticks(gravity: f64) -> i32 {
    if gravity < f64::from(NO_GRAVITY) {
        return i32::MAX;
    }
    let ticks = FLYING_TICKS * (BASE_GRAVITY / gravity).max(1.0);
    let truncated = ticks as i32;
    if ticks > f64::from(truncated) {
        truncated + 1
    } else {
        truncated
    }
}
