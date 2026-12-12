use super::random_pos::default_random_pos;
use super::stroll::RandomStrollGoal;
use crate::flags::{Flag, Flags};
use crate::mob::MobView;
use crate::selector::Goal;

const HORIZONTAL: i32 = 10;
const VERTICAL: i32 = 7;
const RETRIES: i32 = 10;
const FISH_SPEED: f64 = 1.0;
const FISH_INTERVAL: i32 = 40;

pub trait SwimmerView: MobView {
    fn swimmable(&self, block: [i32; 3]) -> bool;
}

pub trait FishView: SwimmerView {
    fn can_random_swim(&self) -> bool;
}

pub fn random_swimmable_pos<C: SwimmerView>(
    mob: &mut C,
    horizontal: i32,
    vertical: i32,
) -> Option<[f64; 3]> {
    let mut target = default_random_pos(mob, horizontal, vertical);
    let mut count = 0;
    while let Some(position) = target
        && !mob.swimmable(position.map(|axis| axis.floor() as i32))
        && count < RETRIES
    {
        count += 1;
        target = default_random_pos(mob, horizontal, vertical);
    }
    target
}

pub struct RandomSwimmingGoal {
    stroll: RandomStrollGoal,
}

impl RandomSwimmingGoal {
    pub fn new(speed_modifier: f64, interval: i32) -> RandomSwimmingGoal {
        RandomSwimmingGoal {
            stroll: RandomStrollGoal::with(speed_modifier, interval, true),
        }
    }

    pub fn trigger(&mut self) {
        self.stroll.trigger();
    }
}

impl<C: SwimmerView> Goal<C> for RandomSwimmingGoal {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Move])
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        self.stroll
            .try_start(mob, |mob| random_swimmable_pos(mob, HORIZONTAL, VERTICAL))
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

pub struct FishSwimGoal {
    swim: RandomSwimmingGoal,
}

impl Default for FishSwimGoal {
    fn default() -> FishSwimGoal {
        FishSwimGoal {
            swim: RandomSwimmingGoal::new(FISH_SPEED, FISH_INTERVAL),
        }
    }
}

impl<C: FishView> Goal<C> for FishSwimGoal {
    fn flags(&self) -> Flags {
        Goal::<C>::flags(&self.swim)
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        mob.can_random_swim() && self.swim.can_use(mob)
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        self.swim.can_continue_to_use(mob)
    }

    fn start(&mut self, mob: &mut C) {
        self.swim.start(mob);
    }

    fn stop(&mut self, mob: &mut C) {
        Goal::<C>::stop(&mut self.swim, mob);
    }
}
