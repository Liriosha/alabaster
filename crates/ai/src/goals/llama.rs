use crate::combat::{CombatTargeting, CombatView};
use crate::flags::{Flag, Flags};
use crate::goals::target::{HurtByTargetGoal, Tracking};
use crate::selector::Goal;

pub trait SpitterView: CombatView {
    fn take_spit(&mut self) -> bool;
}

pub trait TraderGuardView: CombatView {
    fn trader_hurt_by(&self) -> Option<Option<(i32, i32)>>;
}

#[derive(Default)]
pub struct LlamaHurtByTargetGoal {
    hurt: HurtByTargetGoal,
}

impl<C: SpitterView> Goal<C> for LlamaHurtByTargetGoal {
    fn flags(&self) -> Flags {
        Goal::<C>::flags(&self.hurt)
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        self.hurt.can_use(mob)
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        if mob.take_spit() {
            return false;
        }
        self.hurt.can_continue_to_use(mob)
    }

    fn start(&mut self, mob: &mut C) {
        self.hurt.start(mob);
    }

    fn stop(&mut self, mob: &mut C) {
        self.hurt.stop(mob);
    }
}

pub struct TraderLlamaDefendWanderingTraderGoal {
    tracking: Tracking,
    owner_last_hurt_by: Option<i32>,
    timestamp: i32,
}

impl Default for TraderLlamaDefendWanderingTraderGoal {
    fn default() -> TraderLlamaDefendWanderingTraderGoal {
        TraderLlamaDefendWanderingTraderGoal {
            tracking: Tracking::new(false),
            owner_last_hurt_by: None,
            timestamp: 0,
        }
    }
}

impl<C: TraderGuardView> Goal<C> for TraderLlamaDefendWanderingTraderGoal {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Target])
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        if !mob.leashed() {
            return false;
        }
        let Some(hurt_by) = mob.trader_hurt_by() else {
            return false;
        };
        self.owner_last_hurt_by = hurt_by.map(|(id, _)| id);
        let Some((id, timestamp)) = hurt_by else {
            return false;
        };
        if timestamp == self.timestamp {
            return false;
        }
        let Some(attacker) = mob.combatant(id) else {
            return false;
        };
        self.tracking
            .can_attack(mob, &attacker, CombatTargeting::new())
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        self.tracking.can_continue_to_use(mob)
    }

    fn start(&mut self, mob: &mut C) {
        mob.set_target(self.owner_last_hurt_by);
        if let Some(Some((_, timestamp))) = mob.trader_hurt_by() {
            self.timestamp = timestamp;
        }
        self.tracking.start();
    }

    fn stop(&mut self, mob: &mut C) {
        self.tracking.stop(mob);
    }
}
