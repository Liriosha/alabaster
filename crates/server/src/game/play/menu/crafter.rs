use calcite_items::ItemStack;

use super::super::{PlayListener, SPECTATOR};
use super::layout::Kind;
use super::{Acting, Holders, Menu};
use crate::world::blocks::Pos;

const GRID_SLOTS: usize = 9;
const INVENTORY_END: usize = 45;

pub(super) fn crafter_data(holders: &Holders, pos: Pos) -> Vec<i32> {
    holders
        .level
        .crafter(pos)
        .map_or_else(|| vec![0; GRID_SLOTS + 1], |crafter| crafter.data())
}

pub(super) fn crafter_moves(index: usize) -> (usize, usize, bool) {
    if index < GRID_SLOTS {
        (GRID_SLOTS, INVENTORY_END, true)
    } else {
        (0, GRID_SLOTS, false)
    }
}

impl Menu {
    pub(super) fn refresh_crafter(&mut self, holders: &Holders) {
        if let Kind::Crafter(pos) = self.kind {
            self.contents.result = holders
                .level
                .crafter_result(pos)
                .filter(|stack: &ItemStack| !stack.is_empty());
        }
    }
}

impl PlayListener {
    pub(super) fn crafter_slot_enabled(&self, acting: &Acting, slot: usize) -> bool {
        let Kind::Crafter(pos) = self.menus.active().kind else {
            return true;
        };
        acting
            .world_level()
            .crafter(pos)
            .is_none_or(|crafter| !crafter.disabled[slot])
    }

    pub(in crate::game::play) fn crafter_slot_state(
        &mut self,
        slot: i32,
        container: i32,
        enabled: bool,
        acting: &mut Acting,
    ) {
        if self.game_mode == SPECTATOR || container != self.menus.active().id {
            return;
        }
        let Kind::Crafter(pos) = self.menus.active().kind else {
            return;
        };
        if let Ok(slot) = usize::try_from(slot) {
            acting
                .world_level_mut()
                .set_crafter_slot(pos, slot, enabled);
        }
    }
}
