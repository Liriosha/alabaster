use calcite_random::RandomSource;

use crate::brain::behavior::{Conditions, Task, Trigger};
use crate::brain::keys::{
    DIG_COOLDOWN, DISTURBANCE_LOCATION, IS_SNIFFING, LOOK_TARGET, ROAR_TARGET, SNIFF_COOLDOWN,
};
use crate::brain::kinds::MemoryKind;
use crate::brain::memory::{EntityRef, MemoryStatus, PositionTracker};

use super::{DIGGING_COOLDOWN, SNIFFING, WardenView};

const SNIFF_COOLDOWN_TICKS: (i32, i32) = (100, 200);
const DIG_COOLDOWN_CONDITIONS: [(MemoryKind, MemoryStatus); 1] =
    [(MemoryKind::DigCooldown, MemoryStatus::Registered)];
const ROAR_TARGET_CONDITIONS: [(MemoryKind, MemoryStatus); 3] = [
    (MemoryKind::RoarTarget, MemoryStatus::ValueAbsent),
    (MemoryKind::AttackTarget, MemoryStatus::ValueAbsent),
    (
        MemoryKind::CantReachWalkTargetSince,
        MemoryStatus::Registered,
    ),
];
const LOOK_CONDITIONS: [(MemoryKind, MemoryStatus); 4] = [
    (MemoryKind::LookTarget, MemoryStatus::Registered),
    (MemoryKind::DisturbanceLocation, MemoryStatus::Registered),
    (MemoryKind::RoarTarget, MemoryStatus::Registered),
    (MemoryKind::AttackTarget, MemoryStatus::ValueAbsent),
];
const SNIFF_CONDITIONS: [(MemoryKind, MemoryStatus); 5] = [
    (MemoryKind::IsSniffing, MemoryStatus::Registered),
    (MemoryKind::WalkTarget, MemoryStatus::Registered),
    (MemoryKind::SniffCooldown, MemoryStatus::ValueAbsent),
    (MemoryKind::NearestAttackable, MemoryStatus::ValuePresent),
    (MemoryKind::DisturbanceLocation, MemoryStatus::ValueAbsent),
];

pub struct DigCooldownSetter;

impl<C: WardenView> Trigger<C> for DigCooldownSetter {
    fn conditions(&self) -> &Conditions {
        &DIG_COOLDOWN_CONDITIONS
    }

    fn run(&mut self, mob: &mut C, _time: i64) -> bool {
        if mob.memories().has(MemoryKind::DigCooldown) {
            mob.memories_mut()
                .set_with_expiry(DIG_COOLDOWN, (), DIGGING_COOLDOWN);
        }
        true
    }
}

pub struct SetRoarTarget;

impl<C: WardenView> Trigger<C> for SetRoarTarget {
    fn conditions(&self) -> &Conditions {
        &ROAR_TARGET_CONDITIONS
    }

    fn run(&mut self, mob: &mut C, _time: i64) -> bool {
        let Some(target) = mob
            .entity_angry_at()
            .filter(|&target| mob.can_target(target))
        else {
            return false;
        };
        mob.memories_mut().set(ROAR_TARGET, EntityRef(target));
        mob.memories_mut()
            .erase(MemoryKind::CantReachWalkTargetSince);
        true
    }
}

#[derive(Default)]
pub struct SetWardenLookTarget {
    last_seen: Option<(i32, [i32; 3])>,
}

impl SetWardenLookTarget {
    fn roar_target_block<C: WardenView>(&mut self, mob: &C, id: i32) -> Option<[i32; 3]> {
        match mob.glimpse(id) {
            Some(glimpse) => {
                let block = glimpse.position.map(|axis| axis.floor() as i32);
                self.last_seen = Some((id, block));
                Some(block)
            }
            None => self
                .last_seen
                .filter(|&(seen, _)| seen == id)
                .map(|(_, block)| block),
        }
    }
}

impl<C: WardenView> Trigger<C> for SetWardenLookTarget {
    fn conditions(&self) -> &Conditions {
        &LOOK_CONDITIONS
    }

    fn run(&mut self, mob: &mut C, _time: i64) -> bool {
        let roaring_at = mob
            .memories()
            .get_copy(ROAR_TARGET)
            .and_then(|EntityRef(id)| self.roar_target_block(mob, id));
        let target = roaring_at.or_else(|| mob.memories().get_copy(DISTURBANCE_LOCATION));
        let Some(target) = target else {
            return false;
        };
        mob.memories_mut()
            .set(LOOK_TARGET, PositionTracker::Block(target));
        true
    }
}

pub struct TryToSniff;

impl<C: WardenView> Trigger<C> for TryToSniff {
    fn conditions(&self) -> &Conditions {
        &SNIFF_CONDITIONS
    }

    fn run(&mut self, mob: &mut C, _time: i64) -> bool {
        mob.memories_mut().set(IS_SNIFFING, ());
        let (min, max) = SNIFF_COOLDOWN_TICKS;
        let cooldown = mob.level_random().next_int_bounded(max - min + 1) + min;
        mob.memories_mut()
            .set_with_expiry(SNIFF_COOLDOWN, (), i64::from(cooldown));
        mob.memories_mut().erase(MemoryKind::WalkTarget);
        mob.set_pose(SNIFFING);
        true
    }
}

#[derive(Default)]
pub struct ForceUnmount;

impl<C: WardenView> Task<C> for ForceUnmount {
    fn entry_condition(&self) -> &Conditions {
        &[]
    }

    fn check_extra_start_conditions(&mut self, mob: &mut C) -> bool {
        mob.passenger()
    }

    fn start(&mut self, mob: &mut C, _time: i64) {
        mob.unride();
    }
}
