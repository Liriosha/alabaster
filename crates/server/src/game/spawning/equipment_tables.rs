use calcite_items::{EquipmentSlot, ItemStack};
use calcite_loot::{EntityParams, loot_table};
use calcite_nbt::Compound;

use crate::game::Game;
use crate::game::entities::Entity;
use crate::game::entities::mob::{self, count_limit, loot_facts, set_item_slot};
use crate::world::block_entities::EquipmentTable;

fn resolve_slot(stack: &ItemStack, taken: &[EquipmentSlot]) -> Option<EquipmentSlot> {
    if stack.is_empty() {
        return None;
    }
    let slot = stack
        .equippable()
        .map_or(EquipmentSlot::MainHand, |equippable| equippable.slot);
    (!taken.contains(&slot)).then_some(slot)
}

impl Game {
    pub(super) fn equip_from_table(&mut self, level: usize, entity: &mut Entity, tag: &Compound) {
        let Some(equipment) = EquipmentTable::read(tag) else {
            return;
        };
        let Some(table) = loot_table(&equipment.table) else {
            return;
        };
        let params = EntityParams {
            this: loot_facts(entity, &self.shared.world.levels[level]),
            texts: entity.loot_texts.clone(),
            ..EntityParams::default()
        };
        let rolled = crate::uncaught::uncaught(self.roll_entity_table(
            level,
            &table,
            0,
            entity.body.position,
            None,
            &params,
        ));
        let mut taken = Vec::new();
        for stack in rolled {
            let Some(slot) = resolve_slot(&stack, &taken) else {
                continue;
            };
            let equipped = match count_limit(slot) {
                Some(limit) => stack.copy_with_count(stack.count.min(limit)),
                None => stack,
            };
            set_item_slot(entity, slot, Some(equipped), &mut Vec::new());
            if let Some(chance) = equipment.drop_chance(slot)
                && let Some(state) = mob::state_mut(entity)
            {
                state.equipment.set_drop_chance(slot, chance);
            }
            taken.push(slot);
        }
    }
}
