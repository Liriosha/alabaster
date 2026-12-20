use calcite_data::attribute_ids::SCALE;
use calcite_items::{EquipmentSlot, ItemStack};

use super::super::MobKind;
use super::super::interact::{Held, Interacted, Interactor, Swing, held_is};
use super::super::wearing::{set_item_slot, slot_for_item};
use super::{ArmorStand, is_hand};
use crate::game::entities::entity::Entity;

const NAME_TAG: &str = "minecraft:name_tag";
const TAKING_OFFSET: i32 = 8;
const PUTTING_OFFSET: i32 = 16;
const SMALL_AGE_SCALE: f32 = 0.5;
const FEET: f64 = 0.1;
const CHEST: f64 = 0.9;
const LEGS: f64 = 0.4;
const HEAD: f64 = 1.6;

fn stand(entity: &Entity) -> &ArmorStand {
    match &super::super::state(entity)
        .expect("only mobs are armor stands")
        .kind
    {
        MobKind::ArmorStand(stand) => stand,
        _ => unreachable!("only armor stands swap equipment"),
    }
}

fn worn(entity: &Entity, slot: EquipmentSlot) -> Option<&ItemStack> {
    super::super::state(entity)?
        .equipment
        .get(slot)
        .filter(|stack| !stack.is_empty())
}

pub fn interact(entity: &mut Entity, player: &Interactor) -> Option<Interacted> {
    if stand(entity).marker() || held_is(player.held, NAME_TAG) {
        return None;
    }
    let held_slot = slot_for_item(entity, player.held);
    if player.held.is_empty() {
        let clicked = clicked_slot(entity, player.location);
        let target = if stand(entity).disabled(clicked) {
            held_slot
        } else {
            clicked
        };
        worn(entity, target)?;
        return swap(entity, target, player);
    }
    if stand(entity).disabled(held_slot) || is_hand(held_slot) && !stand(entity).show_arms() {
        return None;
    }
    swap(entity, held_slot, player)
}

fn clicked_slot(entity: &Entity, location: [f64; 3]) -> EquipmentSlot {
    let small = stand(entity).small();
    let scale =
        super::super::state(entity).map_or(1.0, |mob| mob.living.attributes.value(SCALE) as f32);
    let age_scale = if small { SMALL_AGE_SCALE } else { 1.0 };
    let y = location[1] / f64::from(scale * age_scale);
    let has = |slot: EquipmentSlot| worn(entity, slot).is_some();
    let pick = |small_value: f64, value: f64| if small { small_value } else { value };
    if y >= FEET && y < FEET + pick(0.8, 0.45) && has(EquipmentSlot::Feet) {
        EquipmentSlot::Feet
    } else if y >= CHEST + pick(0.3, 0.0) && y < CHEST + pick(1.0, 0.7) && has(EquipmentSlot::Chest)
    {
        EquipmentSlot::Chest
    } else if y >= LEGS && y < LEGS + pick(1.0, 0.8) && has(EquipmentSlot::Legs) {
        EquipmentSlot::Legs
    } else if y >= HEAD && has(EquipmentSlot::Head) {
        EquipmentSlot::Head
    } else if !has(EquipmentSlot::MainHand) && has(EquipmentSlot::OffHand) {
        EquipmentSlot::OffHand
    } else {
        EquipmentSlot::MainHand
    }
}

fn swap(entity: &mut Entity, slot: EquipmentSlot, player: &Interactor) -> Option<Interacted> {
    let current = worn(entity, slot).cloned();
    let locked = |offset: i32| stand(entity).locked(slot, offset);
    if current.is_some() && locked(TAKING_OFFSET) || current.is_none() && locked(PUTTING_OFFSET) {
        return None;
    }
    let held = player.held;
    let mut effects = Vec::new();
    let outcome = if player.infinite && current.is_none() && !held.is_empty() {
        set_item_slot(entity, slot, Some(held.copy_with_count(1)), &mut effects);
        Held::Kept
    } else if held.is_empty() || held.count <= 1 {
        set_item_slot(
            entity,
            slot,
            Some(held.clone()).filter(|stack| !stack.is_empty()),
            &mut effects,
        );
        Held::Swapped(current)
    } else if current.is_some() {
        return None;
    } else {
        set_item_slot(entity, slot, Some(held.copy_with_count(1)), &mut effects);
        Held::Consumed
    };
    Some(Interacted {
        swing: Some(Swing::Server),
        held: outcome,
        effects,
    })
}
