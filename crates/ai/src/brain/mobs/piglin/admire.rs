use crate::brain::behavior::{Conditions, Trigger};
use crate::brain::behaviors::closer_than;
use crate::brain::keys::{ATTACK_TARGET, NEAREST_VISIBLE_WANTED_ITEM};
use crate::brain::kinds::MemoryKind;
use crate::brain::memory::{EntityRef, MemoryStatus};

use super::super::hoglin::{Kin, has_memory, kin_of};
use super::anger::broadcast_anger_target;
use super::{
    ADMIRING_ITEM, DISABLE_WALK_TO_ADMIRE_ITEM, HUNTED_RECENTLY, NEAREST_VISIBLE_ADULT_PIGLINS,
    NEAREST_VISIBLE_HUNTABLE_HOGLIN, OffHand, PiglinView, TIME_BETWEEN_HUNTS,
    TIME_TRYING_TO_REACH_ADMIRE_ITEM, dont_kill_any_more_hoglins_for_a_while, sample,
    set_anger_target,
};

const START_ADMIRING: [(MemoryKind, MemoryStatus); 4] = [
    (
        MemoryKind::NearestVisibleWantedItem,
        MemoryStatus::ValuePresent,
    ),
    (MemoryKind::AdmiringItem, MemoryStatus::ValueAbsent),
    (MemoryKind::AdmiringDisabled, MemoryStatus::ValueAbsent),
    (
        MemoryKind::DisableWalkToAdmireItem,
        MemoryStatus::ValueAbsent,
    ),
];
const TOO_FAR: [(MemoryKind, MemoryStatus); 2] = [
    (MemoryKind::AdmiringItem, MemoryStatus::ValuePresent),
    (
        MemoryKind::NearestVisibleWantedItem,
        MemoryStatus::Registered,
    ),
];
const TIRED: [(MemoryKind, MemoryStatus); 4] = [
    (MemoryKind::AdmiringItem, MemoryStatus::ValuePresent),
    (
        MemoryKind::NearestVisibleWantedItem,
        MemoryStatus::ValuePresent,
    ),
    (
        MemoryKind::TimeTryingToReachAdmireItem,
        MemoryStatus::Registered,
    ),
    (
        MemoryKind::DisableWalkToAdmireItem,
        MemoryStatus::Registered,
    ),
];
const NO_LONGER_ADMIRING: [(MemoryKind, MemoryStatus); 1] =
    [(MemoryKind::AdmiringItem, MemoryStatus::ValueAbsent)];
const HUNT: [(MemoryKind, MemoryStatus); 4] = [
    (
        MemoryKind::NearestVisibleHuntableHoglin,
        MemoryStatus::ValuePresent,
    ),
    (MemoryKind::AngryAt, MemoryStatus::ValueAbsent),
    (MemoryKind::HuntedRecently, MemoryStatus::ValueAbsent),
    (
        MemoryKind::NearestVisibleAdultPiglins,
        MemoryStatus::Registered,
    ),
];
const HOGLIN_KILLED: [(MemoryKind, MemoryStatus); 2] = [
    (MemoryKind::AttackTarget, MemoryStatus::ValuePresent),
    (MemoryKind::HuntedRecently, MemoryStatus::Registered),
];

pub struct StartAdmiringItemIfSeen {
    duration: i64,
}

impl StartAdmiringItemIfSeen {
    pub fn new(duration: i32) -> StartAdmiringItemIfSeen {
        StartAdmiringItemIfSeen {
            duration: i64::from(duration),
        }
    }
}

impl<C: PiglinView> Trigger<C> for StartAdmiringItemIfSeen {
    fn conditions(&self) -> &Conditions {
        &START_ADMIRING
    }

    fn run(&mut self, mob: &mut C, _time: i64) -> bool {
        let EntityRef(item) = mob
            .memories()
            .get_copy(NEAREST_VISIBLE_WANTED_ITEM)
            .expect("the wanted item is present");
        if !mob.loved_item(item) {
            return false;
        }
        mob.memories_mut()
            .set_with_expiry(ADMIRING_ITEM, true, self.duration);
        true
    }
}

pub struct StopAdmiringIfItemTooFarAway {
    max_distance: f64,
}

impl StopAdmiringIfItemTooFarAway {
    pub fn new(max_distance: i32) -> StopAdmiringIfItemTooFarAway {
        StopAdmiringIfItemTooFarAway {
            max_distance: f64::from(max_distance),
        }
    }
}

impl<C: PiglinView> Trigger<C> for StopAdmiringIfItemTooFarAway {
    fn conditions(&self) -> &Conditions {
        &TOO_FAR
    }

    fn run(&mut self, mob: &mut C, _time: i64) -> bool {
        if mob.off_hand() != OffHand::Empty {
            return false;
        }
        let near = mob
            .memories()
            .get_copy(NEAREST_VISIBLE_WANTED_ITEM)
            .and_then(|EntityRef(item)| mob.glimpse(item))
            .is_some_and(|item| closer_than(item.position, mob.position(), self.max_distance));
        if near {
            return false;
        }
        mob.memories_mut().erase(MemoryKind::AdmiringItem);
        true
    }
}

pub struct StopAdmiringIfTiredOfTryingToReachItem {
    max_time: i32,
    disable_time: i64,
}

impl StopAdmiringIfTiredOfTryingToReachItem {
    pub fn new(max_time: i32, disable_time: i32) -> StopAdmiringIfTiredOfTryingToReachItem {
        StopAdmiringIfTiredOfTryingToReachItem {
            max_time,
            disable_time: i64::from(disable_time),
        }
    }
}

impl<C: PiglinView> Trigger<C> for StopAdmiringIfTiredOfTryingToReachItem {
    fn conditions(&self) -> &Conditions {
        &TIRED
    }

    fn run(&mut self, mob: &mut C, _time: i64) -> bool {
        if mob.off_hand() != OffHand::Empty {
            return false;
        }
        let memories = mob.memories_mut();
        match memories.get_copy(TIME_TRYING_TO_REACH_ADMIRE_ITEM) {
            None => memories.set(TIME_TRYING_TO_REACH_ADMIRE_ITEM, 0),
            Some(time) if time > self.max_time => {
                memories.erase(MemoryKind::AdmiringItem);
                memories.erase(MemoryKind::TimeTryingToReachAdmireItem);
                memories.set_with_expiry(DISABLE_WALK_TO_ADMIRE_ITEM, true, self.disable_time);
            }
            Some(time) => memories.set(TIME_TRYING_TO_REACH_ADMIRE_ITEM, time + 1),
        }
        true
    }
}

pub struct StopHoldingItemIfNoLongerAdmiring;

impl<C: PiglinView> Trigger<C> for StopHoldingItemIfNoLongerAdmiring {
    fn conditions(&self) -> &Conditions {
        &NO_LONGER_ADMIRING
    }

    fn run(&mut self, mob: &mut C, _time: i64) -> bool {
        if matches!(mob.off_hand(), OffHand::Empty | OffHand::Blocking) {
            return false;
        }
        mob.stop_holding_off_hand(true);
        true
    }
}

pub struct StartHuntingHoglin;

impl<C: PiglinView> Trigger<C> for StartHuntingHoglin {
    fn conditions(&self) -> &Conditions {
        &HUNT
    }

    fn run(&mut self, mob: &mut C, _time: i64) -> bool {
        let piglins = mob
            .memories()
            .get(NEAREST_VISIBLE_ADULT_PIGLINS)
            .map(|found| found.0.clone());
        let others_hunted = piglins.as_ref().is_some_and(|piglins| {
            piglins
                .iter()
                .any(|&piglin| has_memory(mob, piglin, MemoryKind::HuntedRecently))
        });
        if mob.baby() || others_hunted {
            return false;
        }
        let EntityRef(target) = mob
            .memories()
            .get_copy(NEAREST_VISIBLE_HUNTABLE_HOGLIN)
            .expect("the huntable hoglin is present");
        let me = mob.me();
        set_anger_target(mob, me, target);
        dont_kill_any_more_hoglins_for_a_while(mob, me);
        broadcast_anger_target(mob, target);
        for piglin in piglins.unwrap_or_default() {
            dont_kill_any_more_hoglins_for_a_while(mob, piglin);
        }
        true
    }
}

pub struct RememberIfHoglinWasKilled;

impl<C: PiglinView> Trigger<C> for RememberIfHoglinWasKilled {
    fn conditions(&self) -> &Conditions {
        &HOGLIN_KILLED
    }

    fn run(&mut self, mob: &mut C, _time: i64) -> bool {
        let EntityRef(target) = mob
            .memories()
            .get_copy(ATTACK_TARGET)
            .expect("the attack target is present");
        let dead = mob
            .living(target)
            .is_some_and(|living| !living.glimpse.alive);
        if kin_of(mob, target) == Kin::Hoglin && dead {
            let duration = sample(mob.level_random(), TIME_BETWEEN_HUNTS);
            mob.memories_mut()
                .set_with_expiry(HUNTED_RECENTLY, true, i64::from(duration));
        }
        true
    }
}
