use calcite_items::ItemStack;

use super::super::PlayListener;
use super::{Acting, Holders};
use crate::world::block_entities::Data;
use crate::world::blocks::Pos;
use crate::world::brewing::{has_potion_contents, is_brewing_fuel, is_potion_input, is_reagent};

const BOTTLES_END: usize = 3;
const INGREDIENT_SLOT: usize = 3;
const FUEL_SLOT: usize = 4;
const INVENTORY_START: usize = 5;
const HOTBAR_START: usize = 32;
const SLOTS_END: usize = 41;

pub(super) fn brewing_data(holders: &Holders, pos: Pos) -> [i32; 4] {
    match holders.level.block_entity(pos).map(|entity| &entity.data) {
        Some(Data::Brewing(stand)) => stand.data(),
        _ => [0; 4],
    }
}

fn inventory_target(index: usize, clicked: &ItemStack) -> (usize, usize) {
    match index {
        _ if is_reagent(clicked) => (INGREDIENT_SLOT, INGREDIENT_SLOT + 1),
        _ if is_potion_input(clicked) => (0, BOTTLES_END),
        INVENTORY_START..HOTBAR_START => (HOTBAR_START, SLOTS_END),
        HOTBAR_START..SLOTS_END => (INVENTORY_START, HOTBAR_START),
        _ => (INVENTORY_START, SLOTS_END),
    }
}

impl PlayListener {
    pub(super) fn quick_move_brewing(
        &mut self,
        index: usize,
        acting: &mut Acting,
    ) -> Option<ItemStack> {
        let clicked = self.menu_item(acting, index)?.clone();
        let mut stack = clicked.clone();
        if index < INVENTORY_START {
            if !self.move_item_stack_to(&mut stack, INVENTORY_START, SLOTS_END, true, acting) {
                return None;
            }
        } else if is_brewing_fuel(&clicked) {
            if self.move_item_stack_to(&mut stack, FUEL_SLOT, FUEL_SLOT + 1, false, acting) {
                self.shrink_in_place(index, &stack, acting);
                return None;
            }
            if is_reagent(&stack)
                && !self.move_item_stack_to(
                    &mut stack,
                    INGREDIENT_SLOT,
                    INGREDIENT_SLOT + 1,
                    false,
                    acting,
                )
            {
                return None;
            }
        } else {
            let (start, end) = inventory_target(index, &clicked);
            if !self.move_item_stack_to(&mut stack, start, end, false, acting) {
                return None;
            }
        }
        if stack.is_empty() {
            self.set_by_player_from(index, None, Some(&clicked), acting);
        } else if let Some(source) = self.menu_item_mut(acting, index) {
            source.count = stack.count;
            self.slot_changed(index, acting);
        }
        if stack.count == clicked.count {
            return None;
        }
        self.on_take(index, &mut clicked.clone(), acting);
        Some(clicked)
    }

    pub(super) fn shrink_in_place(&mut self, index: usize, stack: &ItemStack, acting: &mut Acting) {
        if stack.is_empty() {
            self.put_menu_item(index, None, acting);
        } else if let Some(source) = self.menu_item_mut(acting, index) {
            source.count = stack.count;
        }
    }

    pub(super) fn take_potion(&mut self, taken: &ItemStack, acting: &mut Acting) {
        if !has_potion_contents(taken) {
            return;
        }
        let board = &*acting.scores.board;
        let mut announcements = Vec::new();
        let (advancements, mut rewards) =
            self.rewards(acting.commands, acting.shared, board, &mut announcements);
        advancements.brewed_potion(taken, &mut rewards);
        acting.others.extend(announcements);
    }
}
