use calcite_data::{BlockState, Direction};
use calcite_items::ItemStack;

use super::Level;
use super::block_entities::{Crafter, Data};
use super::blocks::{Pos, UPDATE_ALL, UPDATE_CLIENTS};
use super::interaction::{Effect, is_true, orientation_front, with_bool};
use super::maps::post_process;
use crate::crafting;

const TRIGGERED: &str = "triggered";
const CRAFTING: &str = "crafting";
const TRIGGER_DELAY: i32 = 4;
const CRAFTING_TICKS: i32 = 6;
const WIDTH: usize = 3;
const FAIL_EVENT: i32 = 1050;
const CRAFT_EVENT: i32 = 1049;
const SMOKE_EVENT: i32 = 2010;

#[derive(Clone, Debug, PartialEq)]
pub struct Crafted {
    pub pos: Pos,
    pub recipe: u16,
    pub ingredients: Vec<ItemStack>,
}

fn front(state: BlockState) -> Direction {
    orientation_front(state).unwrap_or(Direction::North)
}

impl Level {
    pub fn crafter(&self, pos: Pos) -> Option<&Crafter> {
        match &self.block_entity(pos)?.data {
            Data::Crafter(crafter) => Some(crafter),
            _ => None,
        }
    }

    pub fn crafter_mut(&mut self, pos: Pos) -> Option<&mut Crafter> {
        match &mut self.block_entity_mut(pos)?.data {
            Data::Crafter(crafter) => Some(crafter),
            _ => None,
        }
    }

    pub fn crafter_result(&self, pos: Pos) -> Option<ItemStack> {
        let crafter = self.crafter(pos)?;
        let grid = crafting::grid(&crafter.container.items, WIDTH, WIDTH);
        if grid.is_empty() {
            return None;
        }
        crafting::assemble(crafting::find_cached(&grid, &mut *self.maps.lock())?, &grid)
    }

    pub fn set_crafter_slot(&mut self, pos: Pos, slot: usize, enabled: bool) {
        let Some(crafter) = self.crafter_mut(pos) else {
            return;
        };
        if slot < crafter.disabled.len() && crafter.container.items[slot].is_none() {
            crafter.disabled[slot] = !enabled;
            self.block_entity_changed(pos);
        }
    }

    pub(in crate::world) fn crafter_neighbor_changed(&mut self, state: BlockState, pos: Pos) {
        let should_trigger = self.has_neighbor_signal(pos);
        let triggered = is_true(state, TRIGGERED);
        if should_trigger && !triggered {
            self.schedule_tick(pos, state.block(), TRIGGER_DELAY);
            self.set_block(pos, with_bool(state, TRIGGERED, true), UPDATE_CLIENTS);
        } else if !should_trigger && triggered {
            self.set_block(
                pos,
                with_bool(with_bool(state, TRIGGERED, false), CRAFTING, false),
                UPDATE_CLIENTS,
            );
        } else {
            return;
        }
        if let Some(crafter) = self.crafter_mut(pos) {
            crafter.triggered = i32::from(should_trigger);
        }
    }

    pub(in crate::world) fn tick_crafter(&mut self, pos: Pos) {
        let Some(crafter) = self.crafter_mut(pos) else {
            return;
        };
        let remaining = crafter.crafting_ticks - 1;
        if remaining < 0 {
            return;
        }
        crafter.crafting_ticks = remaining;
        if remaining == 0 {
            let state = self.block(pos);
            self.set_block(pos, with_bool(state, CRAFTING, false), UPDATE_ALL);
        }
    }

    pub(in crate::world) fn crafter_tick(&mut self, state: BlockState, pos: Pos) {
        let Some(crafter) = self.crafter(pos) else {
            return;
        };
        let items = crafter.container.items.clone();
        let grid = crafting::grid(&items, WIDTH, WIDTH);
        let found = crafting::find_cached(&grid, &mut *self.maps.lock());
        let Some((recipe, mut result)) = found
            .and_then(|recipe| Some((recipe, crafting::assemble(recipe, &grid)?)))
            .filter(|(_, result)| !result.is_empty())
        else {
            self.level_event(FAIL_EVENT, pos, 0);
            return;
        };
        let remainders = crafting::remaining_for(recipe, &grid);
        if let Some(crafter) = self.crafter_mut(pos) {
            crafter.crafting_ticks = CRAFTING_TICKS;
        }
        self.set_block(pos, with_bool(state, CRAFTING, true), UPDATE_CLIENTS);
        post_process(&mut result, &mut self.maps.lock());
        self.dispense_crafted(pos, state, result, (recipe, &items));
        for remainder in remainders
            .into_iter()
            .flatten()
            .filter(|stack| !stack.is_empty())
        {
            self.dispense_crafted(pos, state, remainder, (recipe, &items));
        }
        if let Some(crafter) = self.crafter_mut(pos) {
            for item in crafter.container.items.iter_mut() {
                if let Some(stack) = item.as_mut() {
                    stack.count -= 1;
                }
                if item.as_ref().is_some_and(ItemStack::is_empty) {
                    *item = None;
                }
            }
        }
        self.block_entity_changed(pos);
    }

    fn dispense_crafted(
        &mut self,
        pos: Pos,
        state: BlockState,
        result: ItemStack,
        (recipe, items): (u16, &[Option<ItemStack>]),
    ) {
        let direction = front(state);
        let mut remaining = result.clone();
        let own = self.hopper_inventory(pos);
        if let Some(mut into) = self.container_at_block(direction.relative(pos)) {
            let limit = into.max_stack_size().min(result.max_stack_size());
            if self.is_crafter(direction.relative(pos)) || result.count > limit {
                while !remaining.is_empty() {
                    let one = remaining.copy_with_count(1);
                    if self
                        .add_item(own, &mut into, one, Some(direction.opposite()))
                        .is_some()
                    {
                        break;
                    }
                    remaining.count -= 1;
                }
            } else {
                while !remaining.is_empty() {
                    let before = remaining.count;
                    remaining = self
                        .add_item(own, &mut into, remaining, Some(direction.opposite()))
                        .unwrap_or_else(|| result.copy_with_count(0));
                    if before == remaining.count {
                        break;
                    }
                }
            }
        }
        if remaining.is_empty() {
            return;
        }
        self.spawn_item(pos, direction, remaining);
        let ingredients = items
            .iter()
            .map(|stack| stack.clone().unwrap_or_else(ItemStack::empty))
            .collect();
        self.queue_effect(Effect::Crafted(Crafted {
            pos,
            recipe,
            ingredients,
        }));
        self.level_event(CRAFT_EVENT, pos, 0);
        self.level_event(SMOKE_EVENT, pos, direction as i32);
    }

    fn is_crafter(&self, pos: Pos) -> bool {
        self.crafter(pos).is_some()
    }
}
