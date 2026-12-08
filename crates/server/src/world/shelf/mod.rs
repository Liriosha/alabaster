mod chain;

use std::sync::LazyLock;

use calcite_data::BlockState;
use calcite_items::ItemStack;

use super::Level;
use super::block_entities::Data;
use super::blocks::{Pos, UPDATE_ALL, sound_event};
use super::game_events::Context;
use super::interaction::{facing, is_true, with, with_bool};

const POWERED: &str = "powered";
const PART: &str = "side_chain";
const UNCONNECTED: &str = "unconnected";
const SLOTS: usize = 3;
const ACTIVATE: &str = "minecraft:block_activate";
const DEACTIVATE: &str = "minecraft:block_deactivate";

static POWER_ON: LazyLock<u32> = LazyLock::new(|| sound_event("minecraft:block.shelf.activate"));
static POWER_OFF: LazyLock<u32> = LazyLock::new(|| sound_event("minecraft:block.shelf.deactivate"));

impl Level {
    pub fn shelf_chain(&self, pos: Pos) -> Vec<Pos> {
        chain::connected_to(self, pos)
    }

    pub(in crate::world) fn shelf_neighbor_changed(&mut self, state: BlockState, pos: Pos) {
        let signal = self.has_neighbor_signal(pos);
        if is_true(state, POWERED) == signal {
            return;
        }
        let mut changed = with_bool(state, POWERED, signal);
        if !signal {
            changed = with(changed, PART, UNCONNECTED);
        }
        self.set_block(pos, changed, UPDATE_ALL);
        self.play_sound(if signal { *POWER_ON } else { *POWER_OFF }, pos, 1.0, 1.0);
        self.block_game_event(
            if signal { ACTIVATE } else { DEACTIVATE },
            pos,
            Context::of(None, Some(changed)),
        );
    }

    pub(in crate::world) fn shelf_placed(&mut self, state: BlockState, pos: Pos, old: BlockState) {
        if is_true(state, POWERED) {
            chain::power_up(self, pos, state, old);
        } else {
            chain::power_down(self, pos, state);
        }
    }

    pub(in crate::world) fn shelf_removed(&mut self, state: BlockState, pos: Pos) {
        self.update_neighbour_for_output_signal(pos, state.block());
        chain::power_down(self, pos, state);
    }

    pub(in crate::world) fn shelf_signal(
        &self,
        state: BlockState,
        pos: Pos,
        direction: calcite_data::Direction,
    ) -> i32 {
        if facing(state).map(calcite_data::Direction::opposite) != Some(direction) {
            return 0;
        }
        let Some(Data::Shelf(shelf)) = self.block_entity(pos).map(|entity| &entity.data) else {
            return 0;
        };
        (0..SLOTS)
            .filter(|slot| {
                shelf.items.items[*slot]
                    .as_ref()
                    .is_some_and(|item| !item.is_empty())
            })
            .map(|slot| 1 << slot)
            .sum()
    }

    pub fn is_shelf(&self, pos: Pos) -> bool {
        matches!(
            self.block_entity(pos).map(|entity| &entity.data),
            Some(Data::Shelf(_))
        )
    }

    pub fn swap_shelf_item(
        &mut self,
        pos: Pos,
        slot: usize,
        stack: Option<ItemStack>,
    ) -> Option<ItemStack> {
        let Some(Data::Shelf(shelf)) = self.block_entity_mut(pos).map(|entity| &mut entity.data)
        else {
            return stack;
        };
        std::mem::replace(
            &mut shelf.items.items[slot],
            stack.filter(|stack| !stack.is_empty()),
        )
        .filter(|item| !item.is_empty())
    }

    pub(in crate::world) fn shelf_set_changed(&mut self, pos: Pos) {
        self.shelf_changed(pos, Some(ACTIVATE));
    }

    pub fn shelf_changed(&mut self, pos: Pos, event: Option<&str>) {
        self.mark_block_entity_changed(pos);
        let state = self.block(pos);
        if let Some(event) = event {
            self.block_game_event(event, pos, Context::of(None, Some(state)));
        }
        self.send_block_updated(pos);
    }
}
