use calcite_items::EquipmentSlot;

use super::PlayListener;
use super::combat::{Arena, DamageSource};
use super::wear::Wear;

const ARMOR_SLOTS: [EquipmentSlot; 4] = [
    EquipmentSlot::Feet,
    EquipmentSlot::Legs,
    EquipmentSlot::Chest,
    EquipmentSlot::Head,
];
const DAMAGE_PER_WEAR: f32 = 4.0;

impl PlayListener {
    pub(super) fn hurt_armor(&mut self, source: &DamageSource, damage: f32, arena: &mut Arena) {
        self.hurt_equipment(source, damage, &ARMOR_SLOTS, arena);
    }

    pub(super) fn hurt_helmet(&mut self, source: &DamageSource, damage: f32, arena: &mut Arena) {
        self.hurt_equipment(source, damage, &[EquipmentSlot::Head], arena);
    }

    fn hurt_equipment(
        &mut self,
        source: &DamageSource,
        damage: f32,
        slots: &[EquipmentSlot],
        arena: &mut Arena,
    ) {
        if damage <= 0.0 {
            return;
        }
        let amount = (damage / DAMAGE_PER_WEAR).max(1.0) as i32;
        for &slot in slots {
            let Some(stack) = self
                .inventory
                .item_by_slot(slot)
                .filter(|stack| !stack.is_empty())
            else {
                continue;
            };
            let worn = stack
                .equippable()
                .is_some_and(|equippable| equippable.damage_on_hurt);
            if !worn || !stack.is_damageable() || !stack.can_be_hurt_by(source.kind as u32) {
                continue;
            }
            self.hurt_equipped(
                slot,
                amount,
                &mut Wear {
                    shared: arena.shared,
                    commands: arena.commands,
                    scores: arena.scores,
                },
            );
        }
    }
}
