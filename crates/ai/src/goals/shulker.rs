use calcite_random::RandomSource;

use super::target::NearestAttackableTargetGoal;
use crate::combat::{CombatTargeting, CombatView, Combatant, Prey};
use crate::flags::{Flag, Flags};
use crate::selector::{Goal, adjusted_tick_delay, reduced_tick_delay};
use crate::targeting::eye_origin;

const OPEN: i32 = 100;
const PEEK: i32 = 30;
const CLOSED: i32 = 0;
const FIRST_SHOT: i32 = 20;
const SHOT_DELAY: i32 = 20;
const SHOT_DELAY_STEPS: i32 = 10;
const SHOT_DELAY_STEP: i32 = 20;
const SHOT_RANGE_SQR: f64 = 400.0;
const LOOK_SPEED: f32 = 180.0;
const PEEK_CHANCE: i32 = 40;
const PEEK_TICKS: i32 = 20;
const PEEK_STEPS: i32 = 3;
const DEFENSE_INTERVAL: i32 = 10;
const FLAT_REACH: f64 = 4.0;

pub trait ShulkerView: CombatView {
    fn set_raw_peek(&mut self, amount: i32);

    fn can_stay(&self) -> bool;

    fn shoot_bullet(&mut self, target: i32);

    fn on_team(&self) -> bool;

    fn attach_axis(&self) -> usize;

    fn own_box(&self) -> [[f64; 3]; 2];

    fn enemies_in(&self, area: [[f64; 3]; 2]) -> Vec<Combatant>;
}

fn living_target<C: ShulkerView>(mob: &C) -> Option<Combatant> {
    mob.target()
        .and_then(|id| mob.combatant(id))
        .filter(|target| target.glimpse.alive)
}

#[derive(Default)]
pub struct ShulkerAttackGoal {
    attack_time: i32,
}

impl<C: ShulkerView> Goal<C> for ShulkerAttackGoal {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Move, Flag::Look])
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        living_target(mob).is_some() && !mob.peaceful()
    }

    fn start(&mut self, mob: &mut C) {
        self.attack_time = FIRST_SHOT;
        mob.set_raw_peek(OPEN);
    }

    fn stop(&mut self, mob: &mut C) {
        mob.set_raw_peek(CLOSED);
    }

    fn requires_update_every_tick(&self) -> bool {
        true
    }

    fn tick(&mut self, mob: &mut C) {
        if mob.peaceful() {
            return;
        }
        self.attack_time -= 1;
        let Some(target) = mob.target().and_then(|id| mob.combatant(id)) else {
            return;
        };
        let glimpse = target.glimpse;
        mob.controls().look.set_look_at_with(
            [glimpse.position[0], glimpse.eye_y, glimpse.position[2]],
            LOOK_SPEED,
            LOOK_SPEED,
        );
        if mob.distance_to_sqr(glimpse.position) >= SHOT_RANGE_SQR {
            mob.set_target(None);
            return;
        }
        if self.attack_time <= 0 {
            self.attack_time =
                SHOT_DELAY + mob.random().next_int_bounded(SHOT_DELAY_STEPS) * SHOT_DELAY_STEP / 2;
            mob.shoot_bullet(glimpse.id);
        }
    }
}

#[derive(Default)]
pub struct ShulkerPeekGoal {
    peek_time: i32,
}

impl<C: ShulkerView> Goal<C> for ShulkerPeekGoal {
    fn flags(&self) -> Flags {
        Flags::of(&[])
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        mob.target().is_none()
            && mob
                .random()
                .next_int_bounded(reduced_tick_delay(PEEK_CHANCE))
                == 0
            && mob.can_stay()
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        mob.target().is_none() && self.peek_time > 0
    }

    fn start(&mut self, mob: &mut C) {
        let ticks = PEEK_TICKS * (1 + mob.random().next_int_bounded(PEEK_STEPS));
        self.peek_time = adjusted_tick_delay(false, ticks);
        mob.set_raw_peek(PEEK);
    }

    fn stop(&mut self, mob: &mut C) {
        if mob.target().is_none() {
            mob.set_raw_peek(CLOSED);
        }
    }

    fn tick(&mut self, _mob: &mut C) {
        self.peek_time -= 1;
    }
}

pub struct ShulkerNearestAttackGoal {
    nearest: NearestAttackableTargetGoal,
}

impl Default for ShulkerNearestAttackGoal {
    fn default() -> ShulkerNearestAttackGoal {
        ShulkerNearestAttackGoal {
            nearest: NearestAttackableTargetGoal::new(Prey::Players, true),
        }
    }
}

impl<C: ShulkerView> Goal<C> for ShulkerNearestAttackGoal {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Target])
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        !mob.peaceful() && Goal::<C>::can_use(&mut self.nearest, mob)
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        Goal::<C>::can_continue_to_use(&mut self.nearest, mob)
    }

    fn start(&mut self, mob: &mut C) {
        Goal::<C>::start(&mut self.nearest, mob);
    }

    fn stop(&mut self, mob: &mut C) {
        Goal::<C>::stop(&mut self.nearest, mob);
    }
}

pub struct ShulkerDefenseAttackGoal {
    nearest: NearestAttackableTargetGoal,
    random_interval: i32,
}

impl Default for ShulkerDefenseAttackGoal {
    fn default() -> ShulkerDefenseAttackGoal {
        ShulkerDefenseAttackGoal {
            nearest: NearestAttackableTargetGoal::with(
                Prey::Class("LivingEntity"),
                DEFENSE_INTERVAL,
                true,
                None,
            ),
            random_interval: reduced_tick_delay(DEFENSE_INTERVAL),
        }
    }
}

fn search_area<C: ShulkerView>(mob: &C, follow: f64) -> [[f64; 3]; 2] {
    let mut reach = [follow; 3];
    reach[mob.attach_axis()] = FLAT_REACH;
    let [low, high] = mob.own_box();
    [
        [0, 1, 2].map(|axis| low[axis] - reach[axis]),
        [0, 1, 2].map(|axis| high[axis] + reach[axis]),
    ]
}

impl<C: ShulkerView> Goal<C> for ShulkerDefenseAttackGoal {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Target])
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        if !mob.on_team() {
            return false;
        }
        if self.random_interval > 0 && mob.random().next_int_bounded(self.random_interval) != 0 {
            return false;
        }
        let follow = self.nearest.tracking.follow_distance(mob);
        let candidates = mob.enemies_in(search_area(mob, follow));
        let origin = eye_origin(mob);
        self.nearest.target = CombatTargeting::new()
            .range(follow)
            .nearest(mob, candidates, origin, |_| true)
            .map(|target| target.glimpse.id);
        self.nearest.target.is_some()
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        Goal::<C>::can_continue_to_use(&mut self.nearest, mob)
    }

    fn start(&mut self, mob: &mut C) {
        Goal::<C>::start(&mut self.nearest, mob);
    }

    fn stop(&mut self, mob: &mut C) {
        Goal::<C>::stop(&mut self.nearest, mob);
    }
}
