mod admire;
mod anger;
mod brute;
mod ride;
mod sensor;

pub use admire::{
    RememberIfHoglinWasKilled, StartAdmiringItemIfSeen, StartHuntingHoglin,
    StopAdmiringIfItemTooFarAway, StopAdmiringIfTiredOfTryingToReachItem,
    StopHoldingItemIfNoLongerAdmiring,
};
pub use anger::{
    angered_by_player, broadcast_anger_target, dont_kill_any_more_hoglins_for_a_while,
    set_anger_target, was_hurt_by,
};
pub use brute::{
    PiglinBruteSpecificSensor, brute_update_activity, brute_was_hurt_by,
    find_nearest_valid_brute_target, is_nearest_valid_brute_target, maybe_play_activity_sound,
};
pub use ride::{
    BabySometimesRideBabyHoglin, MAX_WALK_DISTANCE_TO_RIDE_TARGET, MOUNT_SPEED, RIDE_DURATION,
    RIDE_ERASED, RIDE_LOOK_DISTANCE, RIDE_REQUIREMENTS, RIDE_START_INTERVAL, Ridden,
    is_baby_riding_baby, wants_to_stop_riding,
};
pub use sensor::PiglinSpecificSensor;

use calcite_random::LegacyRandom;

use crate::brain::Activity;
use crate::brain::behavior::BrainView;
use crate::brain::behaviors::RiderView;
use crate::brain::keys::{AVOID_TARGET, NEAREST_VISIBLE_ATTACKABLE_PLAYER};
use crate::brain::kinds::MemoryKind;
use crate::brain::memory::{EntityRef, Memory, MemoryStatus};
use crate::brain::sensors::attackable;

use super::hoglin::{Kin, NetherView, kin_of, position_of};

pub const ADMIRE_DURATION: i32 = 119;
pub const MAX_DISTANCE_TO_WALK_TO_ITEM: i32 = 9;
pub const MAX_TIME_TO_WALK_TO_ITEM: i32 = 200;
pub const DISABLE_ADMIRE_WALKING: i32 = 200;
pub const CELEBRATION_TIME: i32 = 300;
pub const TIME_BETWEEN_HUNTS: (i32, i32) = (600, 2400);
pub const BABY_FLEE_DURATION: i64 = 100;
pub const HIT_BY_PLAYER_MEMORY_TIMEOUT: i64 = 400;
pub const RETREAT_DURATION: (i32, i32) = (100, 400);
pub const MELEE_ATTACK_COOLDOWN: i32 = 20;
pub const EAT_COOLDOWN: i64 = 200;
pub const AVOIDING_DISTANCE: i32 = 12;
pub const LOOK_DISTANCE: f32 = 8.0;
pub const LOVED_ITEM_LOOK_DISTANCE: f32 = 14.0;
pub const INTERACTION_RANGE: i32 = 8;
pub const PLAYER_INTERACTION_RANGE: i32 = 4;
pub const CROSSBOW_TOO_CLOSE: i32 = 5;
pub const STRAFE_SPEED: f32 = 0.75;
pub const ZOMBIFIED_DISTANCE: f64 = 6.0;
pub const AVOID_ZOMBIFIED_DURATION: (i32, i32) = (100, 140);
pub const BABY_AVOID_NEMESIS_DURATION: (i32, i32) = (100, 140);
pub const DANCE_CHANCE: f32 = 0.1;
pub const AVOIDING_SPEED: f32 = 1.0;
pub const GOING_TO_ITEM_SPEED: f32 = 1.0;
pub const CELEBRATE_SPEED: f32 = 1.0;
pub const DANCING_SPEED: f32 = 0.6;
pub const IDLING_SPEED: f32 = 0.6;
pub const ATTACK_SPEED: f32 = 1.0;
pub const REPELLENT_DISTANCE: i32 = 8;
pub const CELEBRATE_CLOSE_ENOUGH: i32 = 2;
pub const DANCE_CLOSE_ENOUGH: i32 = 4;
pub const IDLE_LOOK_DURATION: (i32, i32) = (30, 60);
pub const CELEBRATE_IDLE_DURATION: (i32, i32) = (10, 20);
pub const CELEBRATE_STROLL: (i32, i32) = (2, 1);
pub const LOOK_WALK_CLOSE_ENOUGH: i32 = 3;
pub const INTERACT_STOP_DISTANCE: i32 = 2;
pub const ACTIVITIES: [Activity; 6] = [
    Activity::AdmireItem,
    Activity::Fight,
    Activity::Avoid,
    Activity::Celebrate,
    Activity::Ride,
    Activity::Idle,
];
pub const FIGHT_REQUIREMENTS: [(MemoryKind, MemoryStatus); 1] =
    [(MemoryKind::AttackTarget, MemoryStatus::ValuePresent)];
pub const FIGHT_ERASED: [MemoryKind; 1] = [MemoryKind::AttackTarget];
pub const AVOID_REQUIREMENTS: [(MemoryKind, MemoryStatus); 1] =
    [(MemoryKind::AvoidTarget, MemoryStatus::ValuePresent)];
pub const AVOID_ERASED: [MemoryKind; 1] = [MemoryKind::AvoidTarget];
pub const ADMIRE_REQUIREMENTS: [(MemoryKind, MemoryStatus); 1] =
    [(MemoryKind::AdmiringItem, MemoryStatus::ValuePresent)];
pub const ADMIRE_ERASED: [MemoryKind; 1] = [MemoryKind::AdmiringItem];
pub const CELEBRATE_REQUIREMENTS: [(MemoryKind, MemoryStatus); 1] =
    [(MemoryKind::CelebrateLocation, MemoryStatus::ValuePresent)];
pub const CELEBRATE_ERASED: [MemoryKind; 1] = [MemoryKind::CelebrateLocation];
pub const ADMIRING_ITEM: Memory<bool> = Memory::of(MemoryKind::AdmiringItem);
pub const ADMIRING_DISABLED: Memory<bool> = Memory::of(MemoryKind::AdmiringDisabled);
pub const TIME_TRYING_TO_REACH_ADMIRE_ITEM: Memory<i32> =
    Memory::of(MemoryKind::TimeTryingToReachAdmireItem);
pub const DISABLE_WALK_TO_ADMIRE_ITEM: Memory<bool> =
    Memory::of(MemoryKind::DisableWalkToAdmireItem);
pub const HUNTED_RECENTLY: Memory<bool> = Memory::of(MemoryKind::HuntedRecently);
pub const CELEBRATE_LOCATION: Memory<[i32; 3]> = Memory::of(MemoryKind::CelebrateLocation);
pub const DANCING: Memory<bool> = Memory::of(MemoryKind::Dancing);
pub const ATE_RECENTLY: Memory<bool> = Memory::of(MemoryKind::AteRecently);
pub const NEAREST_VISIBLE_NEMESIS: Memory<EntityRef> =
    Memory::of(MemoryKind::NearestVisibleNemesis);
pub const NEAREST_VISIBLE_ZOMBIFIED: Memory<EntityRef> =
    Memory::of(MemoryKind::NearestVisibleZombified);
pub const NEAREST_VISIBLE_HUNTABLE_HOGLIN: Memory<EntityRef> =
    Memory::of(MemoryKind::NearestVisibleHuntableHoglin);
pub const NEAREST_VISIBLE_BABY_HOGLIN: Memory<EntityRef> =
    Memory::of(MemoryKind::NearestVisibleBabyHoglin);
pub const NEAREST_TARGETABLE_PLAYER_NOT_WEARING_GOLD: Memory<EntityRef> =
    Memory::of(MemoryKind::NearestTargetablePlayerNotWearingGold);
pub const NEAREST_PLAYER_HOLDING_WANTED_ITEM: Memory<EntityRef> =
    Memory::of(MemoryKind::NearestPlayerHoldingWantedItem);
pub const NEARBY_ADULT_PIGLINS: Memory<crate::brain::memory::Entities> =
    Memory::of(MemoryKind::NearbyAdultPiglins);
pub const NEAREST_VISIBLE_ADULT_PIGLINS: Memory<crate::brain::memory::Entities> =
    Memory::of(MemoryKind::NearestVisibleAdultPiglins);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OffHand {
    Empty,
    Loved,
    Blocking,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PiglinSound {
    Angry,
    Retreat,
    Admiring,
    Celebrate,
    Jealous,
    Ambient,
}

pub trait PiglinView: NetherView + RiderView {
    fn allied_between(&self, one: i32, other: i32) -> bool;

    fn off_hand(&self) -> OffHand;

    fn has_crossbow(&self) -> bool;

    fn hunts(&self, piglin: i32) -> bool;

    fn huntable(&self, hoglin: i32) -> bool;

    fn holds_loved_item(&self, id: i32) -> bool;

    fn loved_item(&self, item: i32) -> bool;

    fn wears_safe_armor(&self, id: i32) -> bool;

    fn uuid_of(&self, id: i32) -> Option<u128>;

    fn converting_piglin(&self) -> bool;

    fn dancing(&self) -> bool;

    fn set_dancing(&mut self, dancing: bool);

    fn piglin_sound(&mut self, sound: PiglinSound);

    fn stop_holding_off_hand(&mut self, bartering: bool);

    fn ridden(&self, id: i32) -> Option<Ridden>;
}

pub fn sample(random: &mut LegacyRandom, (min, max): (i32, i32)) -> i32 {
    use calcite_random::RandomSource;
    random.next_int_bounded(max - min + 1) + min
}

pub fn update_activity<C: PiglinView>(mob: &mut C) {
    let old = mob.mind().active_non_core_activity();
    mob.mind_mut()
        .set_active_activity_to_first_valid(&ACTIVITIES);
    let new = mob.mind().active_non_core_activity();
    if old != new
        && let Some(sound) = sound_for_current_activity(mob)
    {
        mob.piglin_sound(sound);
    }
    let aggressive = mob.memories().has(MemoryKind::AttackTarget);
    mob.set_aggressive(aggressive);
    if !mob.memories().has(MemoryKind::RideTarget) && is_baby_riding_baby(mob) {
        mob.stop_riding();
    }
    if !mob.memories().has(MemoryKind::CelebrateLocation) {
        mob.memories_mut().erase(MemoryKind::Dancing);
    }
    let dancing = mob.memories().has(MemoryKind::Dancing);
    mob.set_dancing(dancing);
}

pub fn sound_for_current_activity<C: PiglinView>(mob: &C) -> Option<PiglinSound> {
    let activity = mob.mind().active_non_core_activity()?;
    Some(if activity == Activity::Fight {
        PiglinSound::Angry
    } else if mob.converting_piglin() || activity == Activity::Avoid && near_avoid_target(mob) {
        PiglinSound::Retreat
    } else if activity == Activity::AdmireItem {
        PiglinSound::Admiring
    } else if activity == Activity::Celebrate {
        PiglinSound::Celebrate
    } else if mob
        .memories()
        .has(MemoryKind::NearestPlayerHoldingWantedItem)
    {
        PiglinSound::Jealous
    } else if mob.memories().has(MemoryKind::NearestRepellent) {
        PiglinSound::Retreat
    } else {
        PiglinSound::Ambient
    })
}

fn near_avoid_target<C: PiglinView>(mob: &C) -> bool {
    let Some(EntityRef(avoided)) = mob.memories().get_copy(AVOID_TARGET) else {
        return false;
    };
    position_of(mob, avoided).is_some_and(|position| {
        crate::brain::behaviors::closer_than(position, mob.position(), f64::from(AVOIDING_DISTANCE))
    })
}

pub fn is_idle<C: BrainView>(mob: &C) -> bool {
    mob.mind().is_active(Activity::Idle)
}

pub fn is_near_zombified<C: PiglinView>(mob: &C) -> bool {
    let Some(EntityRef(zombified)) = mob.memories().get_copy(NEAREST_VISIBLE_ZOMBIFIED) else {
        return false;
    };
    position_of(mob, zombified).is_some_and(|position| {
        crate::brain::behaviors::closer_than(position, mob.position(), ZOMBIFIED_DISTANCE)
    })
}

pub fn is_zombified(kin: Kin) -> bool {
    matches!(kin, Kin::ZombifiedPiglin | Kin::Zoglin)
}

pub fn angry_target<C: PiglinView>(mob: &C) -> Option<i32> {
    let uuid = mob.memories().get_copy(crate::brain::keys::ANGRY_AT)?;
    mob.living_by_uuid(uuid).map(|(living, _)| living.id())
}

pub fn find_nearest_valid_attack_target<C: PiglinView>(mob: &mut C) -> Option<i32> {
    if is_near_zombified(mob) {
        return None;
    }
    if let Some(angry) = angry_target(mob)
        && anger::attackable_ignoring_line_of_sight(mob, angry)
    {
        return Some(angry);
    }
    if mob.memories().has(MemoryKind::UniversalAnger)
        && let Some(EntityRef(player)) = mob.memories().get_copy(NEAREST_VISIBLE_ATTACKABLE_PLAYER)
    {
        return Some(player);
    }
    if let Some(EntityRef(nemesis)) = mob.memories().get_copy(NEAREST_VISIBLE_NEMESIS) {
        return Some(nemesis);
    }
    let EntityRef(player) = mob
        .memories()
        .get_copy(NEAREST_TARGETABLE_PLAYER_NOT_WEARING_GOLD)?;
    let combatant = mob.combatant(player)?;
    attackable(mob, &combatant).then_some(player)
}

pub fn is_nearest_valid_attack_target<C: PiglinView>(mob: &mut C, target: i32) -> bool {
    find_nearest_valid_attack_target(mob) == Some(target)
}

pub fn wants_to_stop_fleeing<C: PiglinView>(mob: &C) -> bool {
    let Some(EntityRef(avoided)) = mob.memories().get_copy(AVOID_TARGET) else {
        return true;
    };
    let kin = kin_of(mob, avoided);
    if kin == Kin::Hoglin {
        return !hoglins_outnumber_piglins(mob);
    }
    is_zombified(kin)
        && !mob
            .memories()
            .is_value(NEAREST_VISIBLE_ZOMBIFIED, &EntityRef(avoided))
}

pub fn hoglins_outnumber_piglins<C: BrainView>(mob: &C) -> bool {
    let piglins = mob
        .memories()
        .get_copy(crate::brain::keys::VISIBLE_ADULT_PIGLIN_COUNT)
        .unwrap_or(0)
        + 1;
    let hoglins = mob
        .memories()
        .get_copy(crate::brain::keys::VISIBLE_ADULT_HOGLIN_COUNT)
        .unwrap_or(0);
    hoglins > piglins
}

pub fn sees_player_holding_loved_item<C: BrainView>(mob: &C) -> bool {
    mob.memories()
        .has(MemoryKind::NearestPlayerHoldingWantedItem)
}

pub fn not_holding_loved_item_in_off_hand<C: PiglinView>(mob: &C) -> bool {
    mob.off_hand() != OffHand::Loved
}

pub fn wants_to_dance(game_time: i64) -> bool {
    use calcite_random::RandomSource;
    LegacyRandom::new(game_time).next_float() < DANCE_CHANCE
}
