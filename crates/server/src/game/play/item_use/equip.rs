use calcite_data::entity_type_id;
use calcite_items::{Equippable, ItemStack};

use super::super::{CREATIVE, PlayListener};
use super::{Held, Swing, UseContext, UseResult};

const PLAYER: &str = "minecraft:player";
const PREVENT_ARMOR_CHANGE: &str = "minecraft:prevent_armor_change";

impl PlayListener {
    pub(super) fn swap_with_equipment_slot(
        &mut self,
        stack: &mut ItemStack,
        equippable: &Equippable,
        context: &mut UseContext,
    ) -> UseResult {
        let player = entity_type_id(PLAYER).expect("vanilla has players") as u32;
        if !equippable.can_be_equipped_by(player) {
            return UseResult::Pass;
        }
        let slot = equippable.slot;
        let creative = self.game_mode == CREATIVE;
        let in_slot = self
            .inventory
            .item_by_slot(slot)
            .filter(|stack| !stack.is_empty())
            .cloned();
        let prevented = in_slot
            .as_ref()
            .is_some_and(|stack| stack.has_enchantment_effect(PREVENT_ARMOR_CHANGE));
        let same = in_slot
            .as_ref()
            .is_some_and(|in_slot| in_slot.same_item_same_components(stack));
        if prevented && !creative || same {
            return UseResult::Fail;
        }
        self.award_item_used(stack.item, context.commands, context.scores);
        self.inventory.set_item_by_slot(slot, None);
        if stack.count <= 1 {
            let to_equipment = stack.clone();
            if !creative {
                stack.count = 0;
            }
            self.set_item_slot(slot, Some(to_equipment), context);
            let held = in_slot.map_or(Held::Same, Held::To);
            return UseResult::Success {
                swing: Swing::Predicted,
                held,
            };
        }
        let to_equipment = stack.copy_with_count(1);
        stack.consume(1, self.has_infinite_materials());
        self.set_item_slot(slot, Some(to_equipment), context);
        if let Some(mut to_inventory) = in_slot
            && !self.add_item(&mut to_inventory)
        {
            self.drop_extra(to_inventory, context.commands);
        }
        UseResult::Success {
            swing: Swing::Predicted,
            held: Held::Same,
        }
    }
}
