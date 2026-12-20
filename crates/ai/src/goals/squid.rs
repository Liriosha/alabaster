use calcite_java::mth;
use calcite_random::RandomSource;

use crate::controls::Controlled;
use crate::flags::Flags;
use crate::mob::{Glimpse, MobView};
use crate::selector::{Goal, reduced_tick_delay};

const IDLE_STOP: i32 = 100;
const TURN_CHANCE: i32 = 50;
const FULL_TURN: f32 = std::f32::consts::TAU;
const SWIM_SPEED: f32 = 0.2;
const SINK_SPEED: f32 = -0.1;
const RISE_SPREAD: f32 = 0.2;
const FLEE_RANGE_SQR: f64 = 100.0;
const FLEE_SPEED: f64 = 3.0;
const FLEE_MIN_DISTANCE: f64 = 5.0;
const FLEE_FALLOFF: f64 = 5.0;
const TICKS_PER_SECOND: f64 = 20.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FleeRoom {
    Water,
    Air,
    Blocked,
}

pub trait SquidView: MobView {
    fn has_movement_vector(&self) -> bool;

    fn set_movement_vector(&mut self, vector: [f64; 3]);

    fn hurt_by_mob(&self) -> Option<Glimpse>;

    fn flee_room(&self, block: [i32; 3]) -> FleeRoom;
}

#[derive(Default)]
pub struct SquidRandomMovementGoal;

impl<C: SquidView> Goal<C> for SquidRandomMovementGoal {
    fn flags(&self) -> Flags {
        Flags::NONE
    }

    fn can_use(&mut self, _mob: &mut C) -> bool {
        true
    }

    fn tick(&mut self, mob: &mut C) {
        if mob.no_action_time() > IDLE_STOP {
            mob.set_movement_vector([0.0; 3]);
            return;
        }
        let turns = mob
            .random()
            .next_int_bounded(reduced_tick_delay(TURN_CHANCE))
            == 0;
        if turns || !mob.in_water() || !mob.has_movement_vector() {
            let angle = mob.random().next_float() * FULL_TURN;
            let rise = SINK_SPEED + mob.random().next_float() * RISE_SPREAD;
            let x = mth::cos(f64::from(angle)) * SWIM_SPEED;
            let z = mth::sin(f64::from(angle)) * SWIM_SPEED;
            mob.set_movement_vector([f64::from(x), f64::from(rise), f64::from(z)]);
        }
    }
}

#[derive(Default)]
pub struct SquidFleeGoal {
    flee_ticks: i32,
}

impl<C: SquidView> Goal<C> for SquidFleeGoal {
    fn flags(&self) -> Flags {
        Flags::NONE
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        mob.in_water()
            && mob
                .hurt_by_mob()
                .is_some_and(|hurt_by| mob.distance_to_sqr(hurt_by.position) < FLEE_RANGE_SQR)
    }

    fn start(&mut self, _mob: &mut C) {
        self.flee_ticks = 0;
    }

    fn requires_update_every_tick(&self) -> bool {
        true
    }

    fn tick(&mut self, mob: &mut C) {
        self.flee_ticks += 1;
        let Some(hurt_by) = mob.hurt_by_mob() else {
            return;
        };
        let position = mob.body().position();
        let mut flee_to: [f64; 3] = [0, 1, 2].map(|axis| position[axis] - hurt_by.position[axis]);
        let block = [0, 1, 2].map(|axis| (position[axis] + flee_to[axis]).floor() as i32);
        let room = mob.flee_room(block);
        if room == FleeRoom::Blocked {
            return;
        }
        let length = flee_to.iter().map(|axis| axis * axis).sum::<f64>().sqrt();
        if length > 0.0 {
            let mut avoid_speed = FLEE_SPEED;
            if length > FLEE_MIN_DISTANCE {
                avoid_speed -= (length - FLEE_MIN_DISTANCE) / FLEE_FALLOFF;
            }
            if avoid_speed > 0.0 {
                flee_to = flee_to.map(|axis| axis * avoid_speed);
            }
        }
        if room == FleeRoom::Air {
            flee_to[1] -= flee_to[1];
        }
        mob.set_movement_vector(flee_to.map(|axis| axis / TICKS_PER_SECOND));
    }
}
