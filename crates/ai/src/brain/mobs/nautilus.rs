use calcite_random::RandomSource;

use crate::brain::Activity;
use crate::brain::behavior::{BrainView, draw_duration};
use crate::brain::behaviors::{ChargeView, is_breeding};
use crate::brain::keys::{ANGRY_AT, ATTACK_TARGET_COOLDOWN};
use crate::brain::kinds::MemoryKind;
use crate::brain::memory::{Memories, MemoryStatus};
use crate::brain::sensors::attackable_ignoring_line_of_sight;
use crate::brain::view::{BrainBody, BrainMob, visible_closest};
use crate::mob::MobView;

pub const TIME_BETWEEN_NON_PLAYER_ATTACKS: (i32, i32) = (2400, 3600);
pub const ANGER_DURATION: i64 = 400;
pub const TIME_BETWEEN_ATTACKS: i32 = 80;
pub const CHARGE_DISTANCES: (f64, f64) = (12.0, 11.0);
pub const KNOCKBACK_FORCE: f32 = 2.0;
pub const REMEMBERED: [MemoryKind; 2] = [MemoryKind::AngryAt, MemoryKind::AttackTargetCooldown];
pub const FIGHT_REQUIREMENTS: [(MemoryKind, MemoryStatus); 4] = [
    (MemoryKind::AttackTarget, MemoryStatus::ValuePresent),
    (MemoryKind::TemptingPlayer, MemoryStatus::ValueAbsent),
    (MemoryKind::BreedTarget, MemoryStatus::ValueAbsent),
    (MemoryKind::ChargeCooldownTicks, MemoryStatus::ValueAbsent),
];
const HOSTILE_HUNT_CHANCE: f32 = 0.5;

pub trait NautilusView: ChargeView {
    fn living_in_water(&self, id: i32) -> bool;

    fn hostile_to_nautiluses(&self, kind: u32) -> bool;
}

fn draw_attack_cooldown(random: &mut impl RandomSource) -> i32 {
    let (min, max) = TIME_BETWEEN_NON_PLAYER_ATTACKS;
    draw_duration(random, min, max)
}

pub fn init_memories(memories: &mut Memories, random: &mut impl RandomSource) {
    memories.set(ATTACK_TARGET_COOLDOWN, draw_attack_cooldown(random));
}

fn attackable_ignoring_sight<C: BrainMob>(mob: &mut C, target: i32) -> bool {
    mob.combatant(target)
        .is_some_and(|combatant| attackable_ignoring_line_of_sight(mob, &combatant))
}

pub fn find_nearest_valid_attack_target<C: NautilusView>(mob: &mut C) -> Option<i32> {
    if is_breeding(mob) || !MobView::in_water(mob) || BrainBody::baby(mob) || mob.tame() {
        return None;
    }
    let angry_at = mob
        .memories()
        .get_copy(ANGRY_AT)
        .and_then(|uuid| mob.living_by_uuid(uuid))
        .map(|(living, _)| living.id());
    if let Some(target) = angry_at
        .filter(|&target| mob.living_in_water(target) && attackable_ignoring_sight(mob, target))
    {
        return Some(target);
    }
    if mob.memories().has(MemoryKind::AttackTargetCooldown) {
        return None;
    }
    let cooldown = draw_attack_cooldown(mob.level_random());
    mob.memories_mut().set(ATTACK_TARGET_COOLDOWN, cooldown);
    if mob.level_random().next_float() < HOSTILE_HUNT_CHANCE {
        return None;
    }
    visible_closest(mob, |mob, living| {
        mob.living_in_water(living.id()) && mob.hostile_to_nautiluses(living.kind)
    })
    .map(|living| living.id())
}

pub fn set_anger_target<C: BrainMob>(mob: &mut C, (target, uuid): (i32, u128)) {
    if !attackable_ignoring_sight(mob, target) {
        return;
    }
    mob.memories_mut()
        .erase(MemoryKind::CantReachWalkTargetSince);
    mob.memories_mut()
        .set_with_expiry(ANGRY_AT, uuid, ANGER_DURATION);
}

pub fn update_activity<C: BrainView>(mob: &mut C) {
    mob.mind_mut()
        .set_active_activity_to_first_valid(&[Activity::Fight, Activity::Idle]);
}
