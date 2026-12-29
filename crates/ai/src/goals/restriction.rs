use super::random_pos::{pos_towards, within_home};
use crate::controls::Controlled;
use crate::flags::{Flag, Flags};
use crate::mob::MobView;
use crate::selector::Goal;

const HORIZONTAL: i32 = 16;
const VERTICAL: i32 = 7;
const CENTER: f64 = 0.5;
const SPREAD: f64 = std::f32::consts::FRAC_PI_2 as f64;

pub struct MoveTowardsRestrictionGoal {
    wanted: [f64; 3],
    speed_modifier: f64,
}

impl MoveTowardsRestrictionGoal {
    pub fn new(speed_modifier: f64) -> MoveTowardsRestrictionGoal {
        MoveTowardsRestrictionGoal {
            wanted: [0.0; 3],
            speed_modifier,
        }
    }
}

impl<C: MobView> Goal<C> for MoveTowardsRestrictionGoal {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Move])
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        if within_home(mob, mob.body().block_position()) {
            return false;
        }
        let Some(home) = mob.home() else {
            return false;
        };
        let [x, y, z] = home.center;
        let towards = [f64::from(x) + CENTER, f64::from(y), f64::from(z) + CENTER];
        let Some(wanted) = pos_towards(mob, HORIZONTAL, VERTICAL, towards, SPREAD) else {
            return false;
        };
        self.wanted = wanted;
        true
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        !mob.navigation_done()
    }

    fn start(&mut self, mob: &mut C) {
        mob.move_to(self.wanted, self.speed_modifier);
    }
}
