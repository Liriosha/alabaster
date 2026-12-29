use calcite_random::RandomSource;

use crate::brain::behavior::{Conditions, Task};
use crate::brain::keys::{ATTACK_TARGET, LOOK_TARGET};
use crate::brain::kinds::MemoryKind;
use crate::brain::memory::{EntityRef, MemoryStatus};
use crate::brain::view::{BrainMob, is_visible};
use crate::goals::CrossbowView;

use super::utils::{closer_than, entity_tracker};

pub const CROSSBOW_ATTACK_TIME_OUT: i32 = 1200;
const ATTACK_DELAY: i32 = 20;
const ATTACK_DELAY_SPREAD: i32 = 20;
const SHOT_POWER: f32 = 1.0;
const ENTRY: [(MemoryKind, MemoryStatus); 2] = [
    (MemoryKind::LookTarget, MemoryStatus::Registered),
    (MemoryKind::AttackTarget, MemoryStatus::ValuePresent),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CrossbowState {
    Uncharged,
    Charging,
    Charged,
    ReadyToAttack,
}

pub struct CrossbowAttack {
    attack_delay: i32,
    state: CrossbowState,
}

impl Default for CrossbowAttack {
    fn default() -> CrossbowAttack {
        CrossbowAttack {
            attack_delay: 0,
            state: CrossbowState::Uncharged,
        }
    }
}

fn attack_target<C: BrainMob>(mob: &C) -> Option<i32> {
    mob.memories()
        .get_copy(ATTACK_TARGET)
        .map(|EntityRef(id)| id)
}

fn within_attack_range<C: BrainMob>(mob: &C, target: i32) -> bool {
    match mob.ranged_weapon_range() {
        Some(range) => mob.glimpse(target).is_some_and(|glimpse| {
            closer_than(
                crate::brain::BrainBody::position(mob),
                glimpse.position,
                f64::from(range),
            )
        }),
        None => mob.within_melee_range(target),
    }
}

impl CrossbowAttack {
    fn usable<C: BrainMob + CrossbowView>(mob: &mut C) -> bool {
        let Some(target) = attack_target(mob) else {
            return false;
        };
        mob.holding_crossbow() && is_visible(mob, target) && within_attack_range(mob, target)
    }

    fn attack<C: BrainMob + CrossbowView>(&mut self, mob: &mut C, target: i32) {
        match self.state {
            CrossbowState::Uncharged => {
                let hand = mob.crossbow_hand();
                mob.start_using_item(hand);
                self.state = CrossbowState::Charging;
                mob.set_charging_crossbow(true);
            }
            CrossbowState::Charging => {
                if !mob.using_item() {
                    self.state = CrossbowState::Uncharged;
                }
                if mob.ticks_using_item() >= mob.charge_duration() {
                    mob.release_using_item();
                    self.state = CrossbowState::Charged;
                    self.attack_delay =
                        ATTACK_DELAY + mob.random().next_int_bounded(ATTACK_DELAY_SPREAD);
                    mob.set_charging_crossbow(false);
                }
            }
            CrossbowState::Charged => {
                self.attack_delay -= 1;
                if self.attack_delay == 0 {
                    self.state = CrossbowState::ReadyToAttack;
                }
            }
            CrossbowState::ReadyToAttack => {
                mob.perform_ranged_attack(target, SHOT_POWER);
                self.state = CrossbowState::Uncharged;
            }
        }
    }
}

impl<C: BrainMob + CrossbowView> Task<C> for CrossbowAttack {
    fn entry_condition(&self) -> &Conditions {
        &ENTRY
    }

    fn check_extra_start_conditions(&mut self, mob: &mut C) -> bool {
        CrossbowAttack::usable(mob)
    }

    fn can_still_use(&mut self, mob: &mut C, _time: i64) -> bool {
        CrossbowAttack::usable(mob)
    }

    fn tick(&mut self, mob: &mut C, _time: i64) {
        let Some(target) = attack_target(mob) else {
            return;
        };
        mob.memories_mut()
            .set(LOOK_TARGET, entity_tracker(target, true));
        self.attack(mob, target);
    }

    fn stop(&mut self, mob: &mut C, _time: i64) {
        if mob.using_item() {
            mob.stop_using_item();
        }
        if mob.holding_crossbow() {
            mob.set_charging_crossbow(false);
        }
    }
}
