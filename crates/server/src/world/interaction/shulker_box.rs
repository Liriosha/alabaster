use calcite_data::BlockState;
use calcite_items::{ItemStack, Patch};

use super::super::Level;
use super::super::blocks::Pos;
use super::two_part::Breaker;

impl Level {
    pub(in crate::world) fn shulker_box_will_destroy(
        &mut self,
        pos: Pos,
        state: BlockState,
        breaker: &Breaker,
    ) {
        if !breaker.prevents_drops {
            return;
        }
        self.unpack_loot(pos, None);
        let Some(entity) = self.block_entity(pos) else {
            return;
        };
        let filled = entity.container().is_some_and(|container| {
            container
                .items
                .iter()
                .flatten()
                .any(|stack| !stack.is_empty())
        });
        if !filled {
            return;
        }
        let components = entity.collect_components();
        let mut stack = ItemStack::new(state.block().item(), 1, Patch::default());
        stack.apply_components(&Patch(
            components
                .into_iter()
                .map(|(id, value)| (id, Some(value)))
                .collect(),
        ));
        self.drop_item(pos.map(|axis| f64::from(axis) + 0.5), stack);
    }
}
