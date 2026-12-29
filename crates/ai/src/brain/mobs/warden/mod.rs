mod acts;
mod sonic_boom;
mod triggers;

use crate::brain::Activity;
use crate::brain::behavior::BrainView;
use crate::brain::keys::{
    ATTACK_TARGET, DIG_COOLDOWN, DISTURBANCE_LOCATION, LOOK_TARGET, NEAREST_ATTACKABLE,
    NEAREST_LIVING_ENTITIES, SNIFF_COOLDOWN,
};
use crate::brain::kinds::MemoryKind;
use crate::brain::memory::{EntityRef, Memories, PositionTracker};
use crate::brain::sensor::Sensor;
use crate::brain::sensors::NearestLivingEntitySensor;
use crate::brain::view::BrainMob;

pub use acts::{Digging, Emerging, Roar, Sniffing};
pub use sonic_boom::{
    DURATION as SONIC_BOOM_DURATION, SONIC_BOOM_COOLDOWN_TICKS, SonicBoom, SonicBoomShot,
    set_sonic_boom_cooldown,
};
pub use triggers::{
    DigCooldownSetter, ForceUnmount, SetRoarTarget, SetWardenLookTarget, TryToSniff,
};

pub const STANDING: i32 = 0;
pub const ROARING: i32 = 11;
pub const SNIFFING: i32 = 12;
pub const EMERGING: i32 = 13;
pub const DIGGING: i32 = 14;
pub const DIGGING_DURATION: i32 = 100;
pub const EMERGE_DURATION: i32 = 134;
pub const ROAR_DURATION: i32 = 84;
pub const SNIFFING_DURATION: i32 = 84;
pub const DIGGING_COOLDOWN: i64 = 1200;
pub const IDLE_SPEED: f32 = 0.5;
pub const INVESTIGATE_SPEED: f32 = 0.7;
pub const FIGHT_SPEED: f32 = 1.2;
pub const MELEE_ATTACK_COOLDOWN: i32 = 18;
pub const SWIM_CHANCE: f32 = 0.8;
pub const LOOK_DURATION: (i32, i32) = (45, 90);
pub const INVESTIGATE_CLOSE_ENOUGH: i32 = 2;
pub const IDLE_WAIT: (i32, i32) = (30, 60);
pub const ON_ATTACK_TARGET_SONIC_BOOM_COOLDOWN: i32 = 200;
const DISTURBANCE_LOCATION_EXPIRY: i64 = 100;
const ACTIVITY_ORDER: [Activity; 7] = [
    Activity::Emerge,
    Activity::Dig,
    Activity::Roar,
    Activity::Fight,
    Activity::Investigate,
    Activity::Sniff,
    Activity::Idle,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WardenSound {
    Dig,
    Agitated,
    Emerge,
    Roar,
    Sniff,
    SonicCharge,
}

pub trait WardenView: BrainMob {
    fn pose(&self) -> i32;

    fn set_pose(&mut self, pose: i32);

    fn play_warden_sound(&mut self, sound: WardenSound);

    fn broadcast_event(&mut self, event: u8);

    fn on_ground(&self) -> bool;

    fn removed(&self) -> bool;

    fn discard(&mut self);

    fn passenger(&self) -> bool;

    fn unride(&mut self);

    fn can_target(&self, id: i32) -> bool;

    fn entity_angry_at(&self) -> Option<i32>;

    fn angry(&self) -> bool;

    fn increase_anger_at(&mut self, id: i32, amount: i32, play_sound: bool);

    fn clear_anger(&mut self, id: i32);

    fn within_border(&self, block: [i32; 3]) -> bool;

    fn closer_than_split(&self, id: i32, horizontal: f64, vertical: f64) -> bool;

    fn dimension_scale(&self) -> f32;

    fn fire_sonic_boom(&mut self, shot: SonicBoomShot);
}

pub fn update_activity<C: BrainView>(mob: &mut C) {
    mob.mind_mut()
        .set_active_activity_to_first_valid(&ACTIVITY_ORDER);
}

pub fn set_dig_cooldown(memories: &mut Memories) {
    if memories.has(MemoryKind::DigCooldown) {
        memories.set_with_expiry(DIG_COOLDOWN, (), DIGGING_COOLDOWN);
    }
}

pub fn set_disturbance_location(memories: &mut Memories, position: [i32; 3], allowed: bool) {
    if !allowed || memories.has(MemoryKind::AttackTarget) {
        return;
    }
    set_dig_cooldown(memories);
    memories.set_with_expiry(SNIFF_COOLDOWN, (), DISTURBANCE_LOCATION_EXPIRY);
    memories.set_with_expiry(
        LOOK_TARGET,
        PositionTracker::Block(position),
        DISTURBANCE_LOCATION_EXPIRY,
    );
    memories.set_with_expiry(DISTURBANCE_LOCATION, position, DISTURBANCE_LOCATION_EXPIRY);
    memories.erase(MemoryKind::WalkTarget);
}

pub fn disturb<C: WardenView>(mob: &mut C, position: [i32; 3]) {
    let allowed = mob.within_border(position) && mob.entity_angry_at().is_none();
    set_disturbance_location(mob.memories_mut(), position, allowed);
}

pub fn set_attack_target(memories: &mut Memories, target: i32) {
    memories.erase(MemoryKind::RoarTarget);
    memories.set(ATTACK_TARGET, EntityRef(target));
    memories.erase(MemoryKind::CantReachWalkTargetSince);
    set_sonic_boom_cooldown(memories, ON_ATTACK_TARGET_SONIC_BOOM_COOLDOWN);
}

pub fn attack_target<C: BrainView>(mob: &C) -> Option<i32> {
    mob.memories()
        .get_copy(ATTACK_TARGET)
        .map(|EntityRef(id)| id)
}

pub fn is_attack_target<C: BrainView>(mob: &C, id: i32) -> bool {
    attack_target(mob) == Some(id)
}

pub fn target_invalid<C: WardenView>(mob: &mut C, target: i32) -> bool {
    !mob.angry() || !mob.can_target(target)
}

pub fn on_target_invalid<C: WardenView>(mob: &mut C, target: i32) {
    if !mob.can_target(target) {
        mob.clear_anger(target);
    }
    set_dig_cooldown(mob.memories_mut());
}

pub struct WardenEntitySensor;

impl<C: WardenView> Sensor<C> for WardenEntitySensor {
    fn requires(&self) -> Vec<MemoryKind> {
        let mut kinds = Sensor::<C>::requires(&NearestLivingEntitySensor);
        kinds.push(MemoryKind::NearestAttackable);
        kinds
    }

    fn sense(&mut self, mob: &mut C) {
        Sensor::<C>::sense(&mut NearestLivingEntitySensor, mob);
        let nearby = mob
            .memories()
            .get(NEAREST_LIVING_ENTITIES)
            .map(|living| living.0.clone())
            .unwrap_or_default();
        let targetable: Vec<(i32, bool)> = nearby
            .into_iter()
            .filter(|&id| mob.can_target(id))
            .map(|id| (id, mob.combatant(id).is_some_and(|target| target.player)))
            .collect();
        let player = targetable.iter().find(|(_, player)| *player);
        let found = player
            .or_else(|| targetable.iter().find(|(_, player)| !*player))
            .map(|&(id, _)| EntityRef(id));
        mob.memories_mut().set_or_erase(NEAREST_ATTACKABLE, found);
    }
}
