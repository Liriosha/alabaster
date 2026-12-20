use super::random_pos::pos_towards;
use crate::combat::CombatView;
use crate::flags::{Flag, Flags};
use crate::selector::Goal;

const HORIZONTAL: i32 = 16;
const VERTICAL: i32 = 7;
const SPREAD: f64 = std::f32::consts::FRAC_PI_2 as f64;

pub struct MoveTowardsTargetGoal {
    target: Option<i32>,
    wanted: [f64; 3],
    speed_modifier: f64,
    within: f32,
}

impl MoveTowardsTargetGoal {
    pub fn new(speed_modifier: f64, within: f32) -> MoveTowardsTargetGoal {
        MoveTowardsTargetGoal {
            target: None,
            wanted: [0.0; 3],
            speed_modifier,
            within,
        }
    }

    fn range(&self) -> f64 {
        f64::from(self.within * self.within)
    }
}

impl<C: CombatView> Goal<C> for MoveTowardsTargetGoal {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Move])
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        self.target = mob.target();
        let Some(target) = self.target.and_then(|id| mob.glimpse(id)) else {
            return false;
        };
        if mob.distance_to_sqr(target.position) > self.range() {
            return false;
        }
        let Some(wanted) = pos_towards(mob, HORIZONTAL, VERTICAL, target.position, SPREAD) else {
            return false;
        };
        self.wanted = wanted;
        true
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        if mob.navigation_done() {
            return false;
        }
        let Some(target) = self
            .target
            .and_then(|id| mob.glimpse(id))
            .filter(|target| target.alive)
        else {
            return false;
        };
        mob.distance_to_sqr(target.position) < self.range()
    }

    fn start(&mut self, mob: &mut C) {
        mob.move_to(self.wanted, self.speed_modifier);
    }

    fn stop(&mut self, _mob: &mut C) {
        self.target = None;
    }
}
