use super::horse::HorseView;
use super::panic::PanicGoal;
use crate::flags::Flags;
use crate::selector::Goal;

const TRAP_RANGE: f64 = 10.0;

pub struct MountPanicGoal {
    panic: PanicGoal,
}

impl MountPanicGoal {
    pub fn new(speed_modifier: f64) -> MountPanicGoal {
        MountPanicGoal {
            panic: PanicGoal::new(speed_modifier),
        }
    }
}

impl<C: HorseView> Goal<C> for MountPanicGoal {
    fn flags(&self) -> Flags {
        <PanicGoal as Goal<C>>::flags(&self.panic)
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        !mob.mob_controlled() && self.panic.can_use(mob)
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        self.panic.can_continue_to_use(mob)
    }

    fn start(&mut self, mob: &mut C) {
        self.panic.start(mob);
    }

    fn stop(&mut self, mob: &mut C) {
        self.panic.stop(mob);
    }

    fn panics(&self) -> bool {
        true
    }
}

pub trait TrapView {
    fn alive_player_within(&self, range: f64) -> bool;

    fn spring_trap(&mut self);
}

#[derive(Default)]
pub struct SkeletonTrapGoal;

impl<C: TrapView> Goal<C> for SkeletonTrapGoal {
    fn flags(&self) -> Flags {
        Flags::NONE
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        mob.alive_player_within(TRAP_RANGE)
    }

    fn tick(&mut self, mob: &mut C) {
        mob.spring_trap();
    }

    fn springs_trap(&self) -> bool {
        true
    }
}
