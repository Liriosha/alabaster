use calcite_items::{EquipmentSlot, ItemStack};
use calcite_loot::{PackedHolder, PackedLoot, SlotItems, empty_slot};

use super::entity::{Behavior, Entity};
use super::projectile::Throwable;
use super::vehicle::Cargo;

pub const EQUIPMENT: [(i32, EquipmentSlot); 8] = [
    (98, EquipmentSlot::MainHand),
    (99, EquipmentSlot::OffHand),
    (100, EquipmentSlot::Feet),
    (101, EquipmentSlot::Legs),
    (102, EquipmentSlot::Chest),
    (103, EquipmentSlot::Head),
    (105, EquipmentSlot::Body),
    (106, EquipmentSlot::Saddle),
];
const CONTENTS: i32 = 0;
pub const INVENTORY_START: i32 = 300;

fn contents(stack: Option<&ItemStack>) -> SlotItems {
    SlotItems::new(vec![(CONTENTS, stack.cloned().unwrap_or_else(empty_slot))])
}

fn cargo_slots(entity: &Entity, cargo: &Cargo) -> SlotItems {
    let packed = cargo.loot.as_ref().map(|loot| PackedLoot {
        holder: PackedHolder::Entity(entity.id),
        table: loot.table.as_str().into(),
        seed: loot.seed,
        origin: entity.body.position,
    });
    SlotItems::of_container(&cargo.items).packed_with(packed)
}

pub fn entity_slots(entity: &Entity) -> SlotItems {
    match &entity.behavior {
        Behavior::Mob(mob) => {
            let equipment = EQUIPMENT.iter().map(|(slot, equipment)| {
                (
                    *slot,
                    mob.equipment
                        .get(*equipment)
                        .cloned()
                        .unwrap_or_else(empty_slot),
                )
            });
            let inventory = mob.kind.slot_inventory().into_iter().flat_map(|inventory| {
                inventory.stacks().enumerate().map(|(index, stack)| {
                    (
                        INVENTORY_START + index as i32,
                        stack.cloned().unwrap_or_else(empty_slot),
                    )
                })
            });
            SlotItems::new(
                equipment
                    .chain(super::mob::equine::steed_slots(entity))
                    .chain(inventory)
                    .collect(),
            )
        }
        Behavior::Item(item) => contents(Some(&item.stack)),
        Behavior::Frame(frame) => contents(Some(&frame.stack)),
        Behavior::Display(super::display::DisplayState::Item(held)) => contents(Some(&held.stack)),
        Behavior::Arrow(arrow) => contents(Some(&arrow.item)),
        Behavior::Projectile(projectile)
            if matches!(
                projectile.throwable,
                Throwable::SmallFireball | Throwable::LargeFireball
            ) =>
        {
            contents(projectile.item.as_ref())
        }
        _ => super::vehicle::cargo(entity)
            .map_or_else(SlotItems::default, |cargo| cargo_slots(entity, cargo)),
    }
}
