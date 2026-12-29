use calcite_random::RandomSource;

use super::random_pos::{air_and_water_pos, hover_pos, land_random_pos};
use super::stroll::RandomStrollGoal;
use crate::flags::{Flag, Flags};
use crate::mob::MobView;
use crate::rotation::tick_start_view_vector;
use crate::selector::Goal;

const WANDER_DISTANCE: i32 = 8;
const HOVER_VERTICAL: i32 = 7;
const HOVER_MAX_HEIGHT: i32 = 3;
const HOVER_MIN_HEIGHT: i32 = 1;
const AIR_VERTICAL: i32 = 4;
const AIR_FLYING_HEIGHT: i32 = -2;
const SPREAD: f64 = std::f32::consts::FRAC_PI_2 as f64;
const SHORE_DISTANCE: i32 = 15;
const PERCH_PROBABILITY: f32 = 0.001;

pub fn flying_position<C: MobView>(mob: &mut C) -> Option<[f64; 3]> {
    let [x, _, z] = tick_start_view_vector(mob.body());
    hover_pos(
        mob,
        [WANDER_DISTANCE, HOVER_VERTICAL],
        [x, z],
        SPREAD,
        [HOVER_MAX_HEIGHT, HOVER_MIN_HEIGHT],
    )
    .or_else(|| {
        air_and_water_pos(
            mob,
            [WANDER_DISTANCE, AIR_VERTICAL],
            AIR_FLYING_HEIGHT,
            [x, z],
            SPREAD,
        )
    })
}

pub struct WaterAvoidingRandomFlyingGoal {
    stroll: RandomStrollGoal,
}

impl WaterAvoidingRandomFlyingGoal {
    pub fn new(speed_modifier: f64) -> WaterAvoidingRandomFlyingGoal {
        WaterAvoidingRandomFlyingGoal {
            stroll: RandomStrollGoal::water_avoiding(speed_modifier),
        }
    }

    pub fn trigger(&mut self) {
        self.stroll.trigger();
    }
}

impl<C: MobView> Goal<C> for WaterAvoidingRandomFlyingGoal {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Move])
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        self.stroll.try_start(mob, flying_position)
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        Goal::<C>::can_continue_to_use(&mut self.stroll, mob)
    }

    fn start(&mut self, mob: &mut C) {
        Goal::<C>::start(&mut self.stroll, mob);
    }

    fn stop(&mut self, mob: &mut C) {
        Goal::<C>::stop(&mut self.stroll, mob);
    }
}

pub trait PerchView: MobView {
    fn tree_perch(&self) -> Option<[f64; 3]>;
}

fn perch_position<C: PerchView>(mob: &mut C) -> Option<[f64; 3]> {
    let mut position = None;
    if mob.in_water() {
        position = land_random_pos(mob, SHORE_DISTANCE, SHORE_DISTANCE);
    }
    if mob.random().next_float() >= PERCH_PROBABILITY {
        position = mob.tree_perch();
    }
    position.or_else(|| flying_position(mob))
}

pub struct ParrotWanderGoal {
    stroll: RandomStrollGoal,
}

impl ParrotWanderGoal {
    pub fn new(speed_modifier: f64) -> ParrotWanderGoal {
        ParrotWanderGoal {
            stroll: RandomStrollGoal::water_avoiding(speed_modifier),
        }
    }
}

impl<C: PerchView> Goal<C> for ParrotWanderGoal {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Move])
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        self.stroll.try_start(mob, perch_position)
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        Goal::<C>::can_continue_to_use(&mut self.stroll, mob)
    }

    fn start(&mut self, mob: &mut C) {
        Goal::<C>::start(&mut self.stroll, mob);
    }

    fn stop(&mut self, mob: &mut C) {
        Goal::<C>::stop(&mut self.stroll, mob);
    }
}
