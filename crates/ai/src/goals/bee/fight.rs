use super::BeeView;
use crate::combat::Prey;
use crate::flags::Flags;
use crate::goals::melee::MeleeAttackGoal;
use crate::goals::target::{HurtByTargetGoal, NearestAttackableTargetGoal};
use crate::selector::Goal;

const ATTACK_SPEED: f64 = 1.4f32 as f64;
const ANGER_INTERVAL: i32 = 10;

fn can_fight<C: BeeView>(mob: &C) -> bool {
    mob.bee_angry() && !mob.has_stung()
}

pub struct BeeAttackGoal {
    melee: MeleeAttackGoal,
}

impl Default for BeeAttackGoal {
    fn default() -> BeeAttackGoal {
        BeeAttackGoal {
            melee: MeleeAttackGoal::new(ATTACK_SPEED, true),
        }
    }
}

impl<C: BeeView> Goal<C> for BeeAttackGoal {
    fn flags(&self) -> Flags {
        <MeleeAttackGoal as Goal<C>>::flags(&self.melee)
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        self.melee.can_use(mob) && can_fight(mob)
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        self.melee.can_continue_to_use(mob) && can_fight(mob)
    }

    fn start(&mut self, mob: &mut C) {
        self.melee.start(mob);
    }

    fn stop(&mut self, mob: &mut C) {
        self.melee.stop(mob);
    }

    fn requires_update_every_tick(&self) -> bool {
        <MeleeAttackGoal as Goal<C>>::requires_update_every_tick(&self.melee)
    }

    fn tick(&mut self, mob: &mut C) {
        self.melee.tick(mob);
    }
}

pub struct BeeBecomeAngryTargetGoal {
    nearest: NearestAttackableTargetGoal,
}

impl Default for BeeBecomeAngryTargetGoal {
    fn default() -> BeeBecomeAngryTargetGoal {
        BeeBecomeAngryTargetGoal {
            nearest: NearestAttackableTargetGoal::angry(Prey::Players, ANGER_INTERVAL, true),
        }
    }
}

impl<C: BeeView> Goal<C> for BeeBecomeAngryTargetGoal {
    fn flags(&self) -> Flags {
        <NearestAttackableTargetGoal as Goal<C>>::flags(&self.nearest)
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        can_fight(mob) && self.nearest.can_use(mob)
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        can_fight(mob) && mob.target().is_some() && self.nearest.can_continue_to_use(mob)
    }

    fn start(&mut self, mob: &mut C) {
        self.nearest.start(mob);
    }

    fn stop(&mut self, mob: &mut C) {
        self.nearest.stop(mob);
    }

    fn tick(&mut self, mob: &mut C) {
        self.nearest.tick(mob);
    }
}

pub struct BeeHurtByOtherGoal {
    hurt_by: HurtByTargetGoal,
}

impl Default for BeeHurtByOtherGoal {
    fn default() -> BeeHurtByOtherGoal {
        BeeHurtByOtherGoal {
            hurt_by: HurtByTargetGoal::alerting_others(&[]),
        }
    }
}

impl<C: BeeView> Goal<C> for BeeHurtByOtherGoal {
    fn flags(&self) -> Flags {
        <HurtByTargetGoal as Goal<C>>::flags(&self.hurt_by)
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        self.hurt_by.can_use(mob)
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        mob.bee_angry() && self.hurt_by.can_continue_to_use(mob)
    }

    fn start(&mut self, mob: &mut C) {
        self.hurt_by.start(mob);
    }

    fn stop(&mut self, mob: &mut C) {
        self.hurt_by.stop(mob);
    }

    fn tick(&mut self, mob: &mut C) {
        self.hurt_by.tick(mob);
    }
}
