use crate::crash_report::{TICKING_BLOCK_ENTITY, TICKING_WORLD, crash};
use calcite_data::{BlockState, Direction};
use calcite_items::{ItemStack, Patch};

use super::super::Level;
use super::super::blocks::Pos;
use super::super::interaction::{BONE_MEAL, COMPOSTABLE, FULL, READY, fill_level};
use super::inventory::{Inventory, Kind};

const ONE_SLOT: [usize; 1] = [0];

pub(super) fn size(state: BlockState) -> usize {
    usize::from(fill_level(state) != FULL)
}

pub(super) fn item(state: BlockState) -> Option<ItemStack> {
    (fill_level(state) == READY).then(|| ItemStack::new(*BONE_MEAL, 1, Patch::default()))
}

pub(super) fn slots(state: BlockState, face: Option<Direction>) -> &'static [usize] {
    match (fill_level(state), face) {
        (READY, Some(Direction::Down)) => &ONE_SLOT,
        (fill, Some(Direction::Up)) if fill < FULL => &ONE_SLOT,
        _ => &[],
    }
}

pub(super) fn accepts(state: BlockState, stack: &ItemStack) -> bool {
    fill_level(state) < FULL && stack.component(COMPOSTABLE).is_some()
}

pub(super) fn gives(state: BlockState, stack: &ItemStack, face: Direction) -> bool {
    fill_level(state) == READY && face == Direction::Down && stack.item == *BONE_MEAL
}

pub(super) fn thrown_title(from: Option<Inventory>) -> &'static str {
    match from {
        Some(Inventory {
            kind: Kind::Hopper, ..
        }) => TICKING_BLOCK_ENTITY,
        _ => TICKING_WORLD,
    }
}

impl Level {
    pub(super) fn composter_slot_changed(
        &mut self,
        state: BlockState,
        pos: Pos,
        stack: Option<&ItemStack>,
        thrown_title: &'static str,
    ) {
        if fill_level(state) == READY {
            self.empty_composter(state, pos, None);
        } else if let Some(stack) = stack.filter(|stack| accepts(state, stack)) {
            self.compost_one(state, pos, stack, None, None)
                .unwrap_or_else(|thrown| crash(thrown_title, thrown.line()));
        }
    }
}
