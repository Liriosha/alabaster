use crate::brain::Activity;
use crate::brain::keys::{
    ANGRY_AT, ATTACK_TARGET, AVOID_TARGET, NEAREST_VISIBLE_ATTACKABLE_PLAYER, UNIVERSAL_ANGER,
};
use crate::brain::kinds::MemoryKind;
use crate::brain::memory::{Entities, EntityRef, MemoryValue};
use crate::brain::sensors::{
    attack_conditions_ignoring_line_of_sight, attackable_ignoring_line_of_sight as attackable_by,
};
use crate::brain::view::is_visible;
use crate::combat::{Combatant, Observer};

use super::super::hoglin::{
    Kin, entity_memory, erase_for, kin_of, much_further_than_attack_target, nearest_target,
    set_expiring_value,
};
use super::{
    ADMIRING_DISABLED, BABY_FLEE_DURATION, HIT_BY_PLAYER_MEMORY_TIMEOUT, HUNTED_RECENTLY,
    NEARBY_ADULT_PIGLINS, NEAREST_VISIBLE_ADULT_PIGLINS, OffHand, PiglinView, RETREAT_DURATION,
    TIME_BETWEEN_HUNTS, hoglins_outnumber_piglins, sample,
};

const ANGER_DURATION: i64 = 600;

pub(super) fn attackable_ignoring_line_of_sight<C: PiglinView>(mob: &mut C, target: i32) -> bool {
    mob.combatant(target)
        .is_some_and(|combatant| attackable_by(mob, &combatant))
}

fn entities<C: PiglinView>(mob: &C, memory: crate::brain::memory::Memory<Entities>) -> Vec<i32> {
    mob.memories()
        .get(memory)
        .map(|found| found.0.clone())
        .unwrap_or_default()
}

fn angry_target_of<C: PiglinView>(mob: &C, piglin: i32) -> Option<i32> {
    let uuid = if piglin == mob.me() {
        mob.memories().get_copy(ANGRY_AT)?
    } else {
        match mob.memory_of(piglin, MemoryKind::AngryAt)? {
            MemoryValue::Uuid(uuid) => uuid,
            _ => return None,
        }
    };
    mob.living_by_uuid(uuid).map(|(living, _)| living.id())
}

fn nearest_visible_targetable_player<C: PiglinView>(mob: &C, piglin: i32) -> Option<i32> {
    entity_memory(mob, piglin, NEAREST_VISIBLE_ATTACKABLE_PLAYER.kind)
}

pub fn dont_kill_any_more_hoglins_for_a_while<C: PiglinView>(mob: &mut C, piglin: i32) {
    let duration = sample(mob.level_random(), TIME_BETWEEN_HUNTS);
    set_expiring_value(mob, piglin, HUNTED_RECENTLY, true, i64::from(duration));
}

fn attackable_by_piglin<C: PiglinView>(mob: &mut C, piglin: i32, target: i32) -> bool {
    if piglin == mob.me() {
        return attackable_ignoring_line_of_sight(mob, target);
    }
    let (Some(combatant), Some(observer)) = (mob.combatant(target), mob.living(piglin)) else {
        return false;
    };
    let attacking = entity_memory(mob, piglin, ATTACK_TARGET.kind) == Some(target);
    let conditions = attack_conditions_ignoring_line_of_sight(mob, attacking);
    let observer = Observer {
        id: piglin,
        position: observer.glimpse.position,
    };
    let allied = |mob: &C| mob.allied_between(piglin, target);
    conditions.test_from(
        mob,
        observer,
        &combatant,
        (|_: &Combatant| true, allied, |_: &mut C| true),
    )
}

pub fn set_anger_target<C: PiglinView>(mob: &mut C, piglin: i32, target: i32) {
    if !attackable_by_piglin(mob, piglin, target) {
        return;
    }
    let Some(uuid) = mob.uuid_of(target) else {
        return;
    };
    erase_for(mob, piglin, MemoryKind::CantReachWalkTargetSince);
    set_expiring_value(mob, piglin, ANGRY_AT, uuid, ANGER_DURATION);
    let kin = kin_of(mob, target);
    if kin == Kin::Hoglin && mob.hunts(piglin) {
        dont_kill_any_more_hoglins_for_a_while(mob, piglin);
    }
    if mob
        .combatant(target)
        .is_some_and(|combatant| combatant.player)
        && mob.universal_anger()
    {
        set_expiring_value(mob, piglin, UNIVERSAL_ANGER, true, ANGER_DURATION);
    }
}

fn set_anger_target_to_nearest_targetable_player_if_found<C: PiglinView>(
    mob: &mut C,
    piglin: i32,
    fallback: i32,
) {
    let target = nearest_visible_targetable_player(mob, piglin).unwrap_or(fallback);
    set_anger_target(mob, piglin, target);
}

pub fn angered_by_player<C: PiglinView>(mob: &mut C, player: i32, only_if_seen: bool) {
    if !mob.mind().is_active(Activity::Idle) || only_if_seen && !is_visible(mob, player) {
        return;
    }
    let me = mob.me();
    if mob.universal_anger() {
        set_anger_target_to_nearest_targetable_player_if_found(mob, me, player);
    } else {
        set_anger_target(mob, me, player);
    }
}

fn set_anger_target_if_closer_than_current<C: PiglinView>(mob: &mut C, piglin: i32, target: i32) {
    let current = angry_target_of(mob, piglin);
    let nearest = nearest_target(mob, piglin, current, target);
    if current != Some(nearest) {
        set_anger_target(mob, piglin, nearest);
    }
}

pub fn broadcast_anger_target<C: PiglinView>(mob: &mut C, target: i32) {
    let hoglin = kin_of(mob, target) == Kin::Hoglin;
    for piglin in entities(mob, NEARBY_ADULT_PIGLINS) {
        if hoglin && (!mob.hunts(piglin) || !mob.huntable(target)) {
            continue;
        }
        set_anger_target_if_closer_than_current(mob, piglin, target);
    }
}

fn broadcast_universal_anger<C: PiglinView>(mob: &mut C) {
    for piglin in entities(mob, NEARBY_ADULT_PIGLINS) {
        if let Some(player) = nearest_visible_targetable_player(mob, piglin) {
            set_anger_target(mob, piglin, player);
        }
    }
}

fn set_avoid_target_and_dont_hunt_for_a_while<C: PiglinView>(
    mob: &mut C,
    piglin: i32,
    target: i32,
) {
    erase_for(mob, piglin, MemoryKind::AngryAt);
    erase_for(mob, piglin, MemoryKind::AttackTarget);
    erase_for(mob, piglin, MemoryKind::WalkTarget);
    let duration = sample(mob.level_random(), RETREAT_DURATION);
    set_expiring_value(
        mob,
        piglin,
        AVOID_TARGET,
        EntityRef(target),
        i64::from(duration),
    );
    dont_kill_any_more_hoglins_for_a_while(mob, piglin);
}

fn broadcast_retreat<C: PiglinView>(mob: &mut C, target: i32) {
    for piglin in entities(mob, NEAREST_VISIBLE_ADULT_PIGLINS) {
        if kin_of(mob, piglin) != Kin::Piglin {
            continue;
        }
        let nearest = nearest_target(
            mob,
            piglin,
            entity_memory(mob, piglin, AVOID_TARGET.kind),
            target,
        );
        let nearest = nearest_target(
            mob,
            piglin,
            entity_memory(mob, piglin, ATTACK_TARGET.kind),
            nearest,
        );
        set_avoid_target_and_dont_hunt_for_a_while(mob, piglin, nearest);
    }
}

pub fn was_hurt_by<C: PiglinView>(mob: &mut C, attacker: i32) {
    let kin = kin_of(mob, attacker);
    if kin == Kin::Piglin {
        return;
    }
    if mob.off_hand() != OffHand::Empty {
        mob.stop_holding_off_hand(false);
    }
    for kind in [
        MemoryKind::CelebrateLocation,
        MemoryKind::Dancing,
        MemoryKind::AdmiringItem,
    ] {
        mob.memories_mut().erase(kind);
    }
    let player = mob
        .combatant(attacker)
        .is_some_and(|combatant| combatant.player);
    if player {
        mob.memories_mut()
            .set_with_expiry(ADMIRING_DISABLED, true, HIT_BY_PLAYER_MEMORY_TIMEOUT);
    }
    if let Some(EntityRef(avoided)) = mob.memories().get_copy(AVOID_TARGET)
        && mob.living(avoided).map(|living| living.kind)
            != mob.living(attacker).map(|living| living.kind)
    {
        mob.memories_mut().erase(MemoryKind::AvoidTarget);
    }
    let me = mob.me();
    if mob.baby() {
        mob.memories_mut()
            .set_with_expiry(AVOID_TARGET, EntityRef(attacker), BABY_FLEE_DURATION);
        if attackable_ignoring_line_of_sight(mob, attacker) {
            broadcast_anger_target(mob, attacker);
        }
    } else if kin == Kin::Hoglin && hoglins_outnumber_piglins(mob) {
        set_avoid_target_and_dont_hunt_for_a_while(mob, me, attacker);
        broadcast_retreat(mob, attacker);
    } else {
        maybe_retaliate(mob, attacker);
    }
}

pub(super) fn maybe_retaliate<C: PiglinView>(mob: &mut C, attacker: i32) {
    if mob.mind().is_active(Activity::Avoid) || !attackable_ignoring_line_of_sight(mob, attacker) {
        return;
    }
    let player = mob
        .combatant(attacker)
        .is_some_and(|combatant| combatant.player);
    if much_further_than_attack_target(mob, attacker) {
        return;
    }
    let me = mob.me();
    if player && mob.universal_anger() {
        set_anger_target_to_nearest_targetable_player_if_found(mob, me, attacker);
        broadcast_universal_anger(mob);
    } else {
        set_anger_target(mob, me, attacker);
        broadcast_anger_target(mob, attacker);
    }
}
