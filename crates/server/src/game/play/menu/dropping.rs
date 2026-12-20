use crate::outbox::Outbox;
use calcite_data::registry;
use calcite_items::ItemStack;

use super::super::scores::Scores;
use super::super::swing::{MAIN_HAND, SwingAnimation};
use super::super::{PlayListener, SPECTATOR};
use super::acting::Drop;
use super::{Acting, present};
use crate::game::entities::throw_movement;

const DROPPED: &str = "minecraft:dropped";
const CUSTOM: &str = "minecraft:custom";
const DROP: &str = "minecraft:drop";
const ITEMS: &str = "minecraft:item";

impl PlayListener {
    pub(super) fn drop_stack(
        &mut self,
        stack: ItemStack,
        from_hand: bool,
        predicted: bool,
        acting: &mut Acting,
    ) {
        let (item, count) = (stack.item, stack.count);
        if let Some(drop) = self.prepare_drop(stack, from_hand, predicted, acting.commands) {
            acting.drop_item(drop);
            if from_hand {
                self.award_drop(item, count, acting.commands, acting.scores);
            }
        }
    }

    pub(in crate::game::play) fn prepare_drop(
        &mut self,
        stack: ItemStack,
        from_hand: bool,
        predicted: bool,
        commands: &Outbox,
    ) -> Option<Drop> {
        if stack.is_empty() {
            return None;
        }
        self.swing_to(commands, MAIN_HAND, SwingAnimation::DEFAULT, !predicted);
        let delta = throw_movement(self);
        Some(Drop {
            stack,
            delta,
            from_hand,
        })
    }

    pub(in crate::game::play) fn award_drop(
        &mut self,
        item: u32,
        count: i32,
        commands: &Outbox,
        scores: &mut Scores,
    ) {
        let name = registry(ITEMS)
            .and_then(|items| items.name_of(item as usize))
            .expect("dropped items are registered");
        self.award_named_stat(DROPPED, name, count, commands, scores);
        self.award_named_stat(CUSTOM, DROP, 1, commands, scores);
    }

    pub(super) fn drop_selected(&mut self, all: bool, acting: &mut Acting) {
        if self.game_mode == SPECTATOR {
            return;
        }
        let selected = self.inventory.selected_slot() as usize;
        let removed = self.inventory.get_mut(selected).map(|stack| {
            let amount = if all { stack.count } else { 1 };
            stack.split(amount)
        });
        let left = present(self.inventory.get(selected).cloned());
        self.inventory.set(selected, left);
        let current = self.inventory.get(selected).cloned();
        let menu = self.menus.active_mut();
        if let Some(index) = menu.find_inventory_slot(selected) {
            menu.force_remote(index, current.as_ref());
        }
        if self.inventory.item_by_slot(self.used_item_hand()).is_none() {
            self.stop_using_item();
        }
        if let Some(removed) = removed {
            self.drop_stack(removed, true, true, acting);
        }
        self.reset_attack_strength();
    }

    pub(super) fn throw_from_slot(&mut self, index: usize, button: i8, acting: &mut Acting) {
        let amount = if button == 0 {
            1
        } else {
            self.menu_item(acting, index).map_or(0, |stack| stack.count)
        };
        let mut taken = self.safe_take(index, amount, i32::MAX, acting);
        if let Some(stack) = taken.clone() {
            self.drop_stack(stack, true, true, acting);
        }
        if button != 1 {
            return;
        }
        while let Some(thrown) = &taken
            && self
                .menu_item(acting, index)
                .is_some_and(|stack| stack.item == thrown.item)
        {
            taken = self.safe_take(index, amount, i32::MAX, acting);
            if let Some(stack) = taken.clone() {
                self.drop_stack(stack, true, true, acting);
            }
        }
    }
}
