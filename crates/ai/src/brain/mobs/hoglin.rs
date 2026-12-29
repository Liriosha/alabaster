use calcite_random::RandomSource;

use crate::brain::Activity;
use crate::brain::ManhattanBox;
use crate::brain::behavior::BrainView;
use crate::brain::keys::{
    ATTACK_TARGET, NEAREST_REPELLENT, NEAREST_VISIBLE_ADULT_HOGLINS, NEAREST_VISIBLE_ADULT_PIGLIN,
    NEAREST_VISIBLE_ATTACKABLE_PLAYER, VISIBLE_ADULT_HOGLIN_COUNT, VISIBLE_ADULT_PIGLIN_COUNT,
};
use crate::brain::kinds::MemoryKind;
use crate::brain::memory::{Entities, EntityRef, Memory, MemoryStatus, MemoryType, MemoryValue};
use crate::brain::sensor::Sensor;
use crate::brain::sensors::attackable;
use crate::brain::view::{BrainMob, visible_all, visible_closest};

use super::super::behaviors::mob_can_attack;

pub const REPELLENT_RANGE: (i32, i32) = (8, 4);
pub const RETREAT_DURATION: (i32, i32) = (100, 400);
pub const ATTACK_DURATION: i64 = 200;
pub const IDLE_PIGLIN_DISTANCE: i32 = 8;
pub const RETREAT_PIGLIN_DISTANCE: i32 = 15;
pub const ATTACK_INTERVAL: i32 = 40;
pub const BABY_ATTACK_INTERVAL: i32 = 15;
pub const REPELLENT_PACIFY_TIME: i32 = 200;
pub const ADULT_FOLLOW_RANGE: (i32, i32) = (5, 16);
pub const AVOIDING_REPELLENT_SPEED: f32 = 1.0;
pub const RETREATING_SPEED: f32 = 1.3;
pub const MAKING_LOVE_SPEED: f32 = 0.6;
pub const IDLING_SPEED: f32 = 0.4;
pub const FOLLOWING_ADULT_SPEED: f32 = 0.6;
pub const FIGHT_REQUIREMENTS: [(MemoryKind, MemoryStatus); 1] =
    [(MemoryKind::AttackTarget, MemoryStatus::ValuePresent)];
pub const FIGHT_ERASED: [MemoryKind; 1] = [MemoryKind::AttackTarget];
pub const AVOID_REQUIREMENTS: [(MemoryKind, MemoryStatus); 1] =
    [(MemoryKind::AvoidTarget, MemoryStatus::ValuePresent)];
pub const AVOID_ERASED: [MemoryKind; 1] = [MemoryKind::AvoidTarget];
const REPELLENT_NEAR_SQR: i32 = 64;
const MUCH_FURTHER: f64 = 4.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kin {
    Piglin,
    PiglinBrute,
    Hoglin,
    Zoglin,
    ZombifiedPiglin,
    Creeper,
    Nemesis,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grunt {
    Ambient,
    Angry,
    Retreat,
}

pub trait NetherView: BrainMob {
    fn kin(&self, kind: u32) -> Kin;

    fn repels(&self, block: [i32; 3]) -> bool;

    fn memory_of(&self, other: i32, kind: MemoryKind) -> Option<MemoryValue>;

    fn remember_expiring(
        &mut self,
        other: i32,
        kind: MemoryKind,
        value: MemoryValue,
        time_to_live: i64,
    );
}

pub trait HoglinView: NetherView {
    fn converting(&self) -> bool;

    fn grunt(&mut self, sound: Grunt);
}

pub fn kin_of<C: NetherView>(mob: &C, id: i32) -> Kin {
    mob.living(id)
        .map_or(Kin::Other, |living| mob.kin(living.kind))
}

pub(crate) fn has_memory<C: NetherView>(mob: &C, who: i32, kind: MemoryKind) -> bool {
    if who == mob.me() {
        mob.memories().has(kind)
    } else {
        mob.memory_of(who, kind).is_some()
    }
}

pub(crate) fn entity_memory<C: NetherView>(mob: &C, who: i32, kind: MemoryKind) -> Option<i32> {
    if who == mob.me() {
        return mob
            .memories()
            .get_copy(Memory::<EntityRef>::of(kind))
            .map(|EntityRef(id)| id);
    }
    match mob.memory_of(who, kind) {
        Some(MemoryValue::Entity(EntityRef(id))) => Some(id),
        _ => None,
    }
}

pub(crate) fn erase_for<C: NetherView>(mob: &mut C, who: i32, kind: MemoryKind) {
    if who == mob.me() {
        mob.memories_mut().erase(kind);
    } else {
        mob.remember_for(who, kind, None);
    }
}

fn set_expiring<C: NetherView>(
    mob: &mut C,
    who: i32,
    kind: MemoryKind,
    target: i32,
    time_to_live: i64,
) {
    set_expiring_value(
        mob,
        who,
        Memory::<EntityRef>::of(kind),
        EntityRef(target),
        time_to_live,
    );
}

pub(crate) fn set_expiring_value<C: NetherView, T: MemoryType>(
    mob: &mut C,
    who: i32,
    memory: Memory<T>,
    value: T,
    time_to_live: i64,
) {
    if who == mob.me() {
        mob.memories_mut()
            .set_with_expiry(memory, value, time_to_live);
    } else {
        mob.remember_expiring(who, memory.kind, value.wrap(), time_to_live);
    }
}

fn distance_sqr(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3)
        .map(|axis| (a[axis] - b[axis]) * (a[axis] - b[axis]))
        .sum()
}

pub(crate) fn position_of<C: NetherView>(mob: &C, id: i32) -> Option<[f64; 3]> {
    if id == mob.me() {
        return Some(mob.position());
    }
    mob.living(id)
        .map(|living| living.glimpse.position)
        .or_else(|| mob.glimpse(id).map(|glimpse| glimpse.position))
}

pub(crate) fn nearest_target<C: NetherView>(
    mob: &C,
    body: i32,
    current: Option<i32>,
    other: i32,
) -> i32 {
    let Some(current) = current else {
        return other;
    };
    let (Some(origin), Some(first), Some(second)) = (
        position_of(mob, body),
        position_of(mob, current),
        position_of(mob, other),
    ) else {
        return other;
    };
    if distance_sqr(origin, first) < distance_sqr(origin, second) {
        current
    } else {
        other
    }
}

pub fn much_further_than_attack_target<C: NetherView>(mob: &C, other: i32) -> bool {
    let Some(current) = entity_memory(mob, mob.me(), MemoryKind::AttackTarget) else {
        return false;
    };
    let origin = mob.position();
    let (Some(current), Some(other)) = (position_of(mob, current), position_of(mob, other)) else {
        return false;
    };
    distance_sqr(origin, other) > distance_sqr(origin, current) + MUCH_FURTHER * MUCH_FURTHER
}

pub struct HoglinSpecificSensor;

impl<C: NetherView> Sensor<C> for HoglinSpecificSensor {
    fn requires(&self) -> Vec<MemoryKind> {
        vec![
            MemoryKind::VisibleMobs,
            MemoryKind::NearestRepellent,
            MemoryKind::NearestVisibleAdultPiglin,
            MemoryKind::NearestVisibleAdultHoglins,
            MemoryKind::VisibleAdultPiglinCount,
            MemoryKind::VisibleAdultHoglinCount,
        ]
    }

    fn sense(&mut self, mob: &mut C) {
        let (horizontal, vertical) = REPELLENT_RANGE;
        let repellent = ManhattanBox::new(mob.block_position(), horizontal, vertical, horizontal)
            .find(|&block| mob.repels(block));
        mob.memories_mut()
            .set_or_erase(NEAREST_REPELLENT, repellent);
        let found = visible_all(mob, |mob, living| {
            !living.baby && matches!(mob.kin(living.kind), Kin::Piglin | Kin::Hoglin)
        });
        let piglins: Vec<i32> = found
            .iter()
            .filter(|living| mob.kin(living.kind) == Kin::Piglin)
            .map(|living| living.id())
            .collect();
        let hoglins: Vec<i32> = found
            .iter()
            .filter(|living| mob.kin(living.kind) == Kin::Hoglin)
            .map(|living| living.id())
            .collect();
        mob.memories_mut().set_or_erase(
            NEAREST_VISIBLE_ADULT_PIGLIN,
            piglins.first().map(|id| EntityRef(*id)),
        );
        let count = hoglins.len() as i32;
        mob.memories_mut()
            .set(NEAREST_VISIBLE_ADULT_HOGLINS, Entities(hoglins));
        mob.memories_mut()
            .set(VISIBLE_ADULT_PIGLIN_COUNT, piglins.len() as i32);
        mob.memories_mut().set(VISIBLE_ADULT_HOGLIN_COUNT, count);
    }
}

pub fn update_activity<C: HoglinView>(mob: &mut C) {
    let old = mob.mind().active_non_core_activity();
    mob.mind_mut().set_active_activity_to_first_valid(&[
        Activity::Fight,
        Activity::Avoid,
        Activity::Idle,
    ]);
    let new = mob.mind().active_non_core_activity();
    if old != new
        && let Some(sound) = sound_for_current_activity(mob)
    {
        mob.grunt(sound);
    }
    let aggressive = mob.memories().has(MemoryKind::AttackTarget);
    mob.set_aggressive(aggressive);
}

pub fn sound_for_current_activity<C: HoglinView>(mob: &C) -> Option<Grunt> {
    sound_for_activity(
        mob.mind().active_non_core_activity(),
        mob.converting(),
        mob.memories().has(MemoryKind::NearestRepellent),
    )
}

pub fn sound_for_activity(
    activity: Option<Activity>,
    converting: bool,
    near_repellent: bool,
) -> Option<Grunt> {
    let activity = activity?;
    Some(if activity == Activity::Avoid || converting {
        Grunt::Retreat
    } else if activity == Activity::Fight {
        Grunt::Angry
    } else if near_repellent {
        Grunt::Retreat
    } else {
        Grunt::Ambient
    })
}

pub fn on_hit_target<C: NetherView>(mob: &mut C, target: i32) {
    if mob.baby() {
        return;
    }
    if kin_of(mob, target) == Kin::Piglin && piglins_outnumber_hoglins(mob) {
        let me = mob.me();
        set_avoid_target(mob, me, target);
        for hoglin in visible_adult_hoglins(mob) {
            retreat_from_nearest_target(mob, hoglin, target);
        }
    } else {
        broadcast_attack_target(mob, target);
    }
}

fn visible_adult_hoglins<C: NetherView>(mob: &C) -> Vec<i32> {
    mob.memories()
        .get(NEAREST_VISIBLE_ADULT_HOGLINS)
        .map(|hoglins| hoglins.0.clone())
        .unwrap_or_default()
}

fn retreat_from_nearest_target<C: NetherView>(mob: &mut C, body: i32, avoid: i32) {
    let nearest = nearest_target(
        mob,
        body,
        entity_memory(mob, body, MemoryKind::AvoidTarget),
        avoid,
    );
    let nearest = nearest_target(
        mob,
        body,
        entity_memory(mob, body, MemoryKind::AttackTarget),
        nearest,
    );
    set_avoid_target(mob, body, nearest);
}

fn set_avoid_target<C: NetherView>(mob: &mut C, body: i32, avoid: i32) {
    erase_for(mob, body, MemoryKind::AttackTarget);
    erase_for(mob, body, MemoryKind::WalkTarget);
    let (min, max) = RETREAT_DURATION;
    let duration = mob.level_random().next_int_bounded(max - min + 1) + min;
    set_expiring(
        mob,
        body,
        MemoryKind::AvoidTarget,
        avoid,
        i64::from(duration),
    );
}

pub fn find_nearest_valid_attack_target<C: BrainMob>(mob: &mut C) -> Option<i32> {
    if is_pacified(mob) || is_breeding(mob) {
        return None;
    }
    mob.memories()
        .get_copy(NEAREST_VISIBLE_ATTACKABLE_PLAYER)
        .map(|EntityRef(id)| id)
}

pub fn near_repellent<C: BrainView>(mob: &C, block: [i32; 3]) -> bool {
    mob.memories()
        .get_copy(NEAREST_REPELLENT)
        .is_some_and(|repellent| {
            let [x, y, z] = [0, 1, 2].map(|axis| repellent[axis] - block[axis]);
            x * x + y * y + z * z < REPELLENT_NEAR_SQR
        })
}

pub fn wants_to_stop_fleeing<C: BrainMob>(mob: &C) -> bool {
    !mob.baby() && !piglins_outnumber_hoglins(mob)
}

fn piglins_outnumber_hoglins<C: BrainMob>(mob: &C) -> bool {
    if mob.baby() {
        return false;
    }
    let piglins = mob
        .memories()
        .get_copy(VISIBLE_ADULT_PIGLIN_COUNT)
        .unwrap_or(0);
    let hoglins = mob
        .memories()
        .get_copy(VISIBLE_ADULT_HOGLIN_COUNT)
        .unwrap_or(0)
        + 1;
    piglins > hoglins
}

pub fn was_hurt_by<C: NetherView>(mob: &mut C, attacker: i32) {
    mob.memories_mut().erase(MemoryKind::Pacified);
    mob.memories_mut().erase(MemoryKind::BreedTarget);
    let me = mob.me();
    if mob.baby() {
        retreat_from_nearest_target(mob, me, attacker);
        return;
    }
    let kin = kin_of(mob, attacker);
    if mob.mind().is_active(Activity::Avoid) && kin == Kin::Piglin
        || kin == Kin::Hoglin
        || much_further_than_attack_target(mob, attacker)
    {
        return;
    }
    let Some(combatant) = mob.combatant(attacker) else {
        return;
    };
    if attackable(mob, &combatant) {
        set_attack_target(mob, me, attacker);
        broadcast_attack_target(mob, attacker);
    }
}

fn set_attack_target<C: NetherView>(mob: &mut C, body: i32, target: i32) {
    erase_for(mob, body, MemoryKind::CantReachWalkTargetSince);
    erase_for(mob, body, MemoryKind::BreedTarget);
    set_expiring(mob, body, MemoryKind::AttackTarget, target, ATTACK_DURATION);
}

fn broadcast_attack_target<C: NetherView>(mob: &mut C, target: i32) {
    for hoglin in visible_adult_hoglins(mob) {
        if has_memory(mob, hoglin, MemoryKind::Pacified) {
            continue;
        }
        let nearest = nearest_target(
            mob,
            hoglin,
            entity_memory(mob, hoglin, MemoryKind::AttackTarget),
            target,
        );
        set_attack_target(mob, hoglin, nearest);
    }
}

pub fn is_pacified<C: BrainView>(mob: &C) -> bool {
    mob.memories().has(MemoryKind::Pacified)
}

pub fn is_breeding<C: BrainView>(mob: &C) -> bool {
    mob.memories().has(MemoryKind::BreedTarget)
}

pub fn zoglin_target<C: NetherView>(mob: &mut C) -> Option<i32> {
    let found = visible_closest(mob, |mob, living| {
        if matches!(mob.kin(living.kind), Kin::Zoglin | Kin::Creeper) {
            return false;
        }
        mob.combatant(living.id())
            .is_some_and(|combatant| attackable(mob, &combatant))
    });
    found.map(|living| living.id())
}

pub fn zoglin_hurt_by<C: NetherView>(mob: &mut C, attacker: i32) {
    if !mob_can_attack(mob, attacker) || much_further_than_attack_target(mob, attacker) {
        return;
    }
    mob.memories_mut()
        .erase(MemoryKind::CantReachWalkTargetSince);
    mob.memories_mut()
        .set_with_expiry(ATTACK_TARGET, EntityRef(attacker), ATTACK_DURATION);
}

pub fn zoglin_update_activity<C: HoglinView>(mob: &mut C) {
    let old = mob.mind().active_non_core_activity();
    mob.mind_mut()
        .set_active_activity_to_first_valid(&[Activity::Fight, Activity::Idle]);
    let new = mob.mind().active_non_core_activity();
    if new == Some(Activity::Fight) && old != Some(Activity::Fight) {
        mob.grunt(Grunt::Angry);
    }
    let aggressive = mob.memories().has(MemoryKind::AttackTarget);
    mob.set_aggressive(aggressive);
}
