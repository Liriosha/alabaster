use crate::combat::CombatView;
use crate::controls::Controlled;
use crate::flags::{Flag, Flags};
use crate::mob::Glimpse;
use crate::selector::Goal;

const GIVE_UP_DISTANCE_SQR: f64 = 225.0;
const SPRINT_DISTANCE_SQR: f64 = 16.0;
const STALK_SPEED: f64 = 0.8;
const SPRINT_SPEED: f64 = 1.33;
const CREEP_SPEED: f64 = 0.6;
const ATTACK_INTERVAL: i32 = 20;
const LOOK_SPEED: f32 = 30.0;

#[derive(Default)]
pub struct OcelotAttackGoal {
    target: Option<i32>,
    attack_time: i32,
}

impl OcelotAttackGoal {
    fn target_now<C: CombatView>(&self, mob: &C) -> Option<Glimpse> {
        self.target
            .and_then(|id| mob.glimpse(id))
            .filter(|target| target.alive)
    }

    fn speed(distance_sqr: f64, melee_radius_sqr: f64) -> f64 {
        if distance_sqr > melee_radius_sqr && distance_sqr < SPRINT_DISTANCE_SQR {
            SPRINT_SPEED
        } else if distance_sqr < GIVE_UP_DISTANCE_SQR {
            CREEP_SPEED
        } else {
            STALK_SPEED
        }
    }
}

impl<C: CombatView> Goal<C> for OcelotAttackGoal {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Move, Flag::Look])
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        let Some(target) = mob.target() else {
            return false;
        };
        self.target = Some(target);
        true
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        let Some(target) = self.target_now(mob) else {
            return false;
        };
        if mob.distance_to_sqr(target.position) > GIVE_UP_DISTANCE_SQR {
            return false;
        }
        !mob.navigation_done() || self.can_use(mob)
    }

    fn stop(&mut self, mob: &mut C) {
        self.target = None;
        mob.stop_navigation();
    }

    fn requires_update_every_tick(&self) -> bool {
        true
    }

    fn tick(&mut self, mob: &mut C) {
        let Some(target) = self.target.and_then(|id| mob.glimpse(id)) else {
            return;
        };
        let (body, controls) = mob.parts();
        controls.look.set_look_at_with(
            [target.position[0], target.eye_y, target.position[2]],
            LOOK_SPEED,
            LOOK_SPEED,
        );
        let reach = body.width() * 2.0;
        let melee_radius_sqr = f64::from(reach * reach);
        let distance_sqr = mob.distance_to_sqr(target.position);
        mob.move_to_entity(
            target.id,
            OcelotAttackGoal::speed(distance_sqr, melee_radius_sqr),
        );
        self.attack_time = (self.attack_time - 1).max(0);
        if distance_sqr <= melee_radius_sqr && self.attack_time <= 0 {
            self.attack_time = ATTACK_INTERVAL;
            mob.hurt_target(target.id);
        }
    }
}
