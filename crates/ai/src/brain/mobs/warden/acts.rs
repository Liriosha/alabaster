use crate::brain::behavior::{Conditions, Task};
use crate::brain::behaviors::entity_tracker;
use crate::brain::keys::{
    LOOK_TARGET, NEAREST_ATTACKABLE, ROAR_SOUND_COOLDOWN, ROAR_SOUND_DELAY, ROAR_TARGET,
};
use crate::brain::kinds::MemoryKind;
use crate::brain::memory::{EntityRef, MemoryStatus};

use super::{
    DIGGING, EMERGING, ROAR_DURATION, ROARING, SNIFFING, STANDING, WardenSound, WardenView,
    disturb, set_attack_target,
};

const ROAR_SOUND_DELAY_TICKS: i64 = 25;
const ROAR_ANGER_INCREASE: i32 = 20;
const DEFAULT_ANGER: i32 = 35;
const SNIFF_ANGER_DISTANCE_XZ: f64 = 6.0;
const SNIFF_ANGER_DISTANCE_Y: f64 = 20.0;
const DIGGING_ENTRY: [(MemoryKind, MemoryStatus); 2] = [
    (MemoryKind::AttackTarget, MemoryStatus::ValueAbsent),
    (MemoryKind::WalkTarget, MemoryStatus::ValueAbsent),
];
const EMERGING_ENTRY: [(MemoryKind, MemoryStatus); 3] = [
    (MemoryKind::IsEmerging, MemoryStatus::ValuePresent),
    (MemoryKind::WalkTarget, MemoryStatus::ValueAbsent),
    (MemoryKind::LookTarget, MemoryStatus::Registered),
];
const ROAR_ENTRY: [(MemoryKind, MemoryStatus); 4] = [
    (MemoryKind::RoarTarget, MemoryStatus::ValuePresent),
    (MemoryKind::AttackTarget, MemoryStatus::ValueAbsent),
    (MemoryKind::RoarSoundCooldown, MemoryStatus::Registered),
    (MemoryKind::RoarSoundDelay, MemoryStatus::Registered),
];
const SNIFFING_ENTRY: [(MemoryKind, MemoryStatus); 7] = [
    (MemoryKind::IsSniffing, MemoryStatus::ValuePresent),
    (MemoryKind::AttackTarget, MemoryStatus::ValueAbsent),
    (MemoryKind::WalkTarget, MemoryStatus::ValueAbsent),
    (MemoryKind::LookTarget, MemoryStatus::Registered),
    (MemoryKind::NearestAttackable, MemoryStatus::Registered),
    (MemoryKind::DisturbanceLocation, MemoryStatus::Registered),
    (MemoryKind::SniffCooldown, MemoryStatus::Registered),
];

#[derive(Default)]
pub struct Digging;

impl<C: WardenView> Task<C> for Digging {
    fn entry_condition(&self) -> &Conditions {
        &DIGGING_ENTRY
    }

    fn check_extra_start_conditions(&mut self, mob: &mut C) -> bool {
        mob.on_ground() || mob.in_water() || mob.in_lava()
    }

    fn can_still_use(&mut self, mob: &mut C, _time: i64) -> bool {
        !mob.removed()
    }

    fn start(&mut self, mob: &mut C, time: i64) {
        if mob.on_ground() {
            mob.set_pose(DIGGING);
            mob.play_warden_sound(WardenSound::Dig);
            return;
        }
        mob.play_warden_sound(WardenSound::Agitated);
        self.stop(mob, time);
    }

    fn stop(&mut self, mob: &mut C, _time: i64) {
        if !mob.removed() {
            mob.discard();
        }
    }
}

#[derive(Default)]
pub struct Emerging;

impl<C: WardenView> Task<C> for Emerging {
    fn entry_condition(&self) -> &Conditions {
        &EMERGING_ENTRY
    }

    fn can_still_use(&mut self, _mob: &mut C, _time: i64) -> bool {
        true
    }

    fn start(&mut self, mob: &mut C, _time: i64) {
        mob.set_pose(EMERGING);
        mob.play_warden_sound(WardenSound::Emerge);
    }

    fn stop(&mut self, mob: &mut C, _time: i64) {
        if mob.pose() == EMERGING {
            mob.set_pose(STANDING);
        }
    }
}

#[derive(Default)]
pub struct Roar;

impl<C: WardenView> Task<C> for Roar {
    fn entry_condition(&self) -> &Conditions {
        &ROAR_ENTRY
    }

    fn can_still_use(&mut self, _mob: &mut C, _time: i64) -> bool {
        true
    }

    fn start(&mut self, mob: &mut C, _time: i64) {
        mob.memories_mut()
            .set_with_expiry(ROAR_SOUND_DELAY, (), ROAR_SOUND_DELAY_TICKS);
        mob.memories_mut().erase(MemoryKind::WalkTarget);
        let EntityRef(target) = mob
            .memories()
            .get_copy(ROAR_TARGET)
            .expect("the roar target is present");
        mob.memories_mut()
            .set(LOOK_TARGET, entity_tracker(target, true));
        mob.set_pose(ROARING);
        mob.increase_anger_at(target, ROAR_ANGER_INCREASE, false);
    }

    fn tick(&mut self, mob: &mut C, _time: i64) {
        if mob.memories().has(MemoryKind::RoarSoundDelay)
            || mob.memories().has(MemoryKind::RoarSoundCooldown)
        {
            return;
        }
        mob.memories_mut().set_with_expiry(
            ROAR_SOUND_COOLDOWN,
            (),
            i64::from(ROAR_DURATION) - ROAR_SOUND_DELAY_TICKS,
        );
        mob.play_warden_sound(WardenSound::Roar);
    }

    fn stop(&mut self, mob: &mut C, _time: i64) {
        if mob.pose() == ROARING {
            mob.set_pose(STANDING);
        }
        if let Some(EntityRef(target)) = mob.memories().get_copy(ROAR_TARGET) {
            set_attack_target(mob.memories_mut(), target);
        }
        mob.memories_mut().erase(MemoryKind::RoarTarget);
    }
}

#[derive(Default)]
pub struct Sniffing;

impl<C: WardenView> Task<C> for Sniffing {
    fn entry_condition(&self) -> &Conditions {
        &SNIFFING_ENTRY
    }

    fn can_still_use(&mut self, _mob: &mut C, _time: i64) -> bool {
        true
    }

    fn start(&mut self, mob: &mut C, _time: i64) {
        mob.play_warden_sound(WardenSound::Sniff);
    }

    fn stop(&mut self, mob: &mut C, _time: i64) {
        if mob.pose() == SNIFFING {
            mob.set_pose(STANDING);
        }
        mob.memories_mut().erase(MemoryKind::IsSniffing);
        let Some(EntityRef(target)) = mob
            .memories()
            .get_copy(NEAREST_ATTACKABLE)
            .filter(|&EntityRef(id)| mob.can_target(id))
        else {
            return;
        };
        if mob.closer_than_split(target, SNIFF_ANGER_DISTANCE_XZ, SNIFF_ANGER_DISTANCE_Y) {
            mob.increase_anger_at(target, DEFAULT_ANGER, true);
        }
        if !mob.memories().has(MemoryKind::DisturbanceLocation)
            && let Some(glimpse) = mob.glimpse(target)
        {
            disturb(mob, glimpse.position.map(|axis| axis.floor() as i32));
        }
    }
}
