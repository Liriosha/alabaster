use calcite_items::{EquipmentSlot, ItemStack};

use super::super::living::health;
use super::super::wearing::can_use_slot;
use super::super::{MobKind, mob_mut, state};
use super::{equine, equip_sound};
use crate::game::entities::data::SILENT;
use crate::game::entities::entity::Entity;
use crate::world::containers::MountFacts;

pub const GEAR: [EquipmentSlot; 2] = [EquipmentSlot::Saddle, EquipmentSlot::Body];

pub fn mount_facts(entity: &Entity) -> Option<MountFacts> {
    let mob = state(entity)?;
    let horse = equine(entity)?;
    let steed = &horse.steed;
    Some(MountFacts {
        kind: entity.kind as u32,
        silent: entity.data.boolean(SILENT),
        first_tick: entity.tick_count == 0,
        saddle_usable: can_use_slot(entity, EquipmentSlot::Saddle),
        body_usable: can_use_slot(entity, EquipmentSlot::Body),
        saddle_sound: equip_sound(horse.breed, EquipmentSlot::Saddle)
            .expect("mounts have a saddle sound"),
        source: mob.sound_source(),
        inventory: steed.inventory_id,
    })
}

pub fn mount_alive(entity: &Entity) -> bool {
    !entity.removed && health(&entity.data) > 0.0
}

pub fn mount_items(entity: &Entity) -> Vec<Option<ItemStack>> {
    let equipment = &state(entity).expect("mounts are mobs").equipment;
    let gear = GEAR.iter().map(|&slot| equipment.get(slot).cloned());
    let chest = equine(entity)
        .map(|equine| equine.steed.items.clone())
        .unwrap_or_default();
    gear.chain(chest).collect()
}

pub fn set_mount_items(entity: &mut Entity, items: &[Option<ItemStack>]) {
    if let MobKind::Equine(equine) = &mut mob_mut(&mut entity.behavior).kind
        && let Some(chest) = items
            .get(GEAR.len()..)
            .filter(|chest| chest.len() == equine.steed.items.len())
    {
        equine.steed.items = chest.to_vec();
    }
}

pub fn set_mount_gear(entity: &mut Entity, slot: EquipmentSlot, stack: Option<ItemStack>) {
    let mob = mob_mut(&mut entity.behavior);
    let equipped = stack.is_some();
    mob.equipment.set(slot, stack);
    if equipped {
        mob.equipment.set_guaranteed_drop(slot);
        mob.persistence_required = true;
    }
}
