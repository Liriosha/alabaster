use calcite_items::ItemStack;
use calcite_loot::{EntityParams, LootParams, SlotItems, SlotSource};

use super::Level;
use super::blocks::Pos;

pub struct SlotRead<'a> {
    pub source: &'a SlotSource,
    pub origin: [f64; 3],
    pub this: &'a EntityParams,
    pub container: &'a SlotItems,
}

impl Level {
    fn with_slot_params<T>(
        &self,
        read: &SlotRead<'_>,
        run: impl FnOnce(&LootParams<'_>) -> T,
    ) -> T {
        let params = LootParams {
            state: None,
            origin: read.origin,
            tool: None,
            breaker: false,
            block_entity: None,
            explosion_radius: None,
            entity: Some(read.this),
            level: self,
            dynamic: &[],
            container: Some(read.container),
            additional_cost: false,
            enchantment: None,
        };
        run(&params)
    }

    pub fn slot_copies(&self, read: &SlotRead<'_>) -> Vec<ItemStack> {
        self.with_slot_params(read, |params| {
            calcite_loot::slot_copies(read.source, params)
        })
    }

    pub fn slot_count(&self, read: &SlotRead<'_>) -> usize {
        self.with_slot_params(read, |params| calcite_loot::slot_count(read.source, params))
    }

    pub fn reads_slot_container(&self, read: &SlotRead<'_>, counting: bool) -> bool {
        self.with_slot_params(read, |params| {
            calcite_loot::reads_container(read.source, params, counting)
        })
    }

    pub fn container_slots(&self, pos: Pos) -> SlotItems {
        SlotItems::of_container(self.command_container_items(pos).unwrap_or_default())
    }
}
