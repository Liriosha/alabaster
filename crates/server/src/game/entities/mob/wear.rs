use calcite_items::{EquipmentSlot, ItemStack};
use calcite_protocol::play;
use calcite_random::LegacyRandom;

use super::enchanted_location::stop_effects_of;
use super::hurt::Place;
use super::{mob_mut, state};
use crate::game::enchanted_conditions::DrawnToolChecks;
use crate::game::entities::entity::Entity;
use crate::game::entities::tick::Effect;
use crate::game::play::{DamageSource, break_event};
use crate::world::Level;

const WEAR_PER_DAMAGE: f32 = 4.0;

pub fn hurt_and_break(
    entity: &mut Entity,
    (slot, amount): (EquipmentSlot, i32),
    (place, random): (&Level, &mut LegacyRandom),
    effects: &mut Vec<Effect>,
) {
    let mob = mob_mut(&mut entity.behavior);
    let Some(mut stack) = mob
        .equipment
        .get(slot)
        .filter(|stack| stack.is_damageable())
        .cloned()
    else {
        return;
    };
    let amount = if amount > 0 {
        stack.durability_change(
            amount,
            &mut DrawnToolChecks {
                place,
                tool: &stack,
                random,
            },
        )
    } else {
        amount
    };
    if amount == 0 {
        return;
    }
    stack.set_damage_value(stack.damage_value() + amount);
    if !stack.is_broken() {
        mob.equipment.set(slot, Some(stack));
        return;
    }
    mob.equipment.set(slot, None);
    equipment_broken(entity, slot, &stack, effects);
}

pub fn equipment_broken(
    entity: &mut Entity,
    slot: EquipmentSlot,
    broken: &ItemStack,
    effects: &mut Vec<Effect>,
) {
    effects.push(Effect::ToTrackers(play::entity_event(
        entity.id,
        break_event(slot),
    )));
    let mob = mob_mut(&mut entity.behavior);
    for modifier in broken.modifiers(slot) {
        mob.living
            .attributes
            .remove_modifier(modifier.attribute, &modifier.id);
    }
    stop_effects_of(mob, slot, broken);
}

pub fn wear_body(
    entity: &mut Entity,
    source: &DamageSource,
    damage: f32,
    place: &Place,
    effects: &mut Vec<Effect>,
) {
    if damage <= 0.0 {
        return;
    }
    let Some(armor) = state(entity).and_then(|mob| mob.equipment.get(EquipmentSlot::Body)) else {
        return;
    };
    let worn = armor
        .equippable()
        .is_some_and(|equippable| equippable.damage_on_hurt)
        && armor.is_damageable()
        && armor.can_be_hurt_by(source.kind as u32);
    if !worn {
        return;
    }
    let amount = (damage / WEAR_PER_DAMAGE).max(1.0) as i32;
    wear_body_by(entity, amount, place, effects);
}

pub fn wear_body_by(entity: &mut Entity, amount: i32, place: &Place, effects: &mut Vec<Effect>) {
    let here = &place.world.levels[place.level];
    here.random.draw_shared(|random| {
        hurt_and_break(
            entity,
            (EquipmentSlot::Body, amount),
            (here, random),
            effects,
        )
    });
}
