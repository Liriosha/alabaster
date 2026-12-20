use calcite_random::RandomSource;

use crate::combat::Prey;
use crate::flags::{Flag, Flags};
use crate::goals::patrol::PatrollerView;
use crate::goals::raid::RaiderView;
use crate::goals::target::NearestAttackableTargetGoal;
use crate::selector::Goal;

const LOOK_SPEED: f32 = 30.0;
const AMBIENT_CHANCE: i32 = 50;
const UNATTACKABLE: &str = "ArmorStand";

pub trait IllagerView: RaiderView + PatrollerView {
    fn in_raid(&self) -> bool;

    fn aggressive(&self) -> bool;

    fn shout_to_raiders(&mut self, target: i32, aggressive: bool);

    fn play_ambient_sound(&mut self);

    fn johnny(&self) -> bool;
}

pub struct HoldGroundAttackGoal {
    hostile_radius_sqr: f32,
}

impl HoldGroundAttackGoal {
    pub fn new(hostile_radius: f32) -> HoldGroundAttackGoal {
        HoldGroundAttackGoal {
            hostile_radius_sqr: hostile_radius * hostile_radius,
        }
    }
}

fn hurt_by_player<C: IllagerView>(mob: &C) -> bool {
    mob.last_hurt_by_mob()
        .is_some_and(|(id, _)| mob.players().iter().any(|player| player.glimpse.id == id))
}

impl<C: IllagerView> Goal<C> for HoldGroundAttackGoal {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Move, Flag::Look])
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        !mob.in_raid()
            && mob.patrolling()
            && mob.target().is_some()
            && !mob.aggressive()
            && !hurt_by_player(mob)
    }

    fn start(&mut self, mob: &mut C) {
        mob.stop_navigation();
        if let Some(target) = mob.target() {
            mob.shout_to_raiders(target, false);
        }
    }

    fn stop(&mut self, mob: &mut C) {
        if let Some(target) = mob.target() {
            mob.shout_to_raiders(target, true);
            mob.set_aggressive(true);
        }
    }

    fn requires_update_every_tick(&self) -> bool {
        true
    }

    fn tick(&mut self, mob: &mut C) {
        let Some(target) = mob.target().and_then(|id| mob.glimpse(id)) else {
            return;
        };
        if mob.distance_to_sqr(target.position) > f64::from(self.hostile_radius_sqr) {
            mob.controls().look.set_look_at_with(
                [target.position[0], target.eye_y, target.position[2]],
                LOOK_SPEED,
                LOOK_SPEED,
            );
            if mob.random().next_int_bounded(AMBIENT_CHANCE) == 0 {
                mob.play_ambient_sound();
            }
        } else {
            mob.set_aggressive(true);
        }
    }
}

pub struct JohnnyAttackGoal {
    nearest: NearestAttackableTargetGoal,
}

impl JohnnyAttackGoal {
    pub fn new(prey: Prey) -> JohnnyAttackGoal {
        JohnnyAttackGoal {
            nearest: NearestAttackableTargetGoal::with(prey, 0, true, None).sparing(UNATTACKABLE),
        }
    }
}

impl<C: IllagerView> Goal<C> for JohnnyAttackGoal {
    fn flags(&self) -> Flags {
        Goal::<C>::flags(&self.nearest)
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        mob.johnny() && Goal::<C>::can_use(&mut self.nearest, mob)
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        Goal::<C>::can_continue_to_use(&mut self.nearest, mob)
    }

    fn start(&mut self, mob: &mut C) {
        Goal::<C>::start(&mut self.nearest, mob);
        mob.set_no_action_time(0);
    }

    fn stop(&mut self, mob: &mut C) {
        Goal::<C>::stop(&mut self.nearest, mob);
    }
}
