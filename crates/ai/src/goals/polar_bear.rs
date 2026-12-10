use crate::combat::{CombatView, Prey};
use crate::flags::{Flag, Flags};
use crate::goals::target::{HurtByTargetGoal, NearestAttackableTargetGoal};
use crate::mob::AnimalView;
use crate::selector::Goal;

const NO_IGNORED: &[&str] = &[];
const PLAYER_INTERVAL: i32 = 20;
const FOLLOW_SCALE: f64 = 0.5;
const CUB_SCAN: [f64; 3] = [8.0, 4.0, 8.0];
const FOX_INTERVAL: i32 = 10;
const FOXES: &str = "Fox";

fn baby<C: AnimalView>(mob: &C) -> bool {
    mob.age() < 0
}

#[derive(Default)]
pub struct PolarBearHurtByTargetGoal {
    hurt_by: HurtByTargetGoal,
}

impl<C: CombatView + AnimalView> Goal<C> for PolarBearHurtByTargetGoal {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Target])
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        Goal::<C>::can_use(&mut self.hurt_by, mob)
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        Goal::<C>::can_continue_to_use(&mut self.hurt_by, mob)
    }

    fn start(&mut self, mob: &mut C) {
        Goal::<C>::start(&mut self.hurt_by, mob);
        if baby(mob) {
            HurtByTargetGoal::alert_others(mob, NO_IGNORED);
            Goal::<C>::stop(&mut self.hurt_by, mob);
        }
    }

    fn stop(&mut self, mob: &mut C) {
        Goal::<C>::stop(&mut self.hurt_by, mob);
    }
}

pub struct PolarBearAttackPlayersGoal {
    nearest: NearestAttackableTargetGoal,
}

impl Default for PolarBearAttackPlayersGoal {
    fn default() -> PolarBearAttackPlayersGoal {
        let nearest = NearestAttackableTargetGoal::with(Prey::Players, PLAYER_INTERVAL, true, None)
            .follow_scaled(FOLLOW_SCALE);
        PolarBearAttackPlayersGoal { nearest }
    }
}

impl<C: CombatView + AnimalView> Goal<C> for PolarBearAttackPlayersGoal {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Target])
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        if baby(mob) || !Goal::<C>::can_use(&mut self.nearest, mob) {
            return false;
        }
        mob.same_kind_nearby(CUB_SCAN)
            .into_iter()
            .any(|id| mob.animal(id).is_some_and(|bear| bear.age < 0))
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

pub struct PolarBearFoxTargetGoal {
    nearest: NearestAttackableTargetGoal,
}

impl Default for PolarBearFoxTargetGoal {
    fn default() -> PolarBearFoxTargetGoal {
        PolarBearFoxTargetGoal {
            nearest: NearestAttackableTargetGoal::with(
                Prey::Class(FOXES),
                FOX_INTERVAL,
                true,
                None,
            ),
        }
    }
}

impl<C: CombatView + AnimalView> Goal<C> for PolarBearFoxTargetGoal {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Target])
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        Goal::<C>::can_use(&mut self.nearest, mob) && !baby(mob)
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
