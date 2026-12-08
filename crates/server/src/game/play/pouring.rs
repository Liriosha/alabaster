use crate::outbox::Outbox;
use calcite_data::entry_id;
use calcite_items::{ItemStack, Patch};
use calcite_protocol::play::BlockHit;

use super::PlayListener;
use super::block_item::Used;
use super::buckets::Filled;
use super::chatting::Followup;
use crate::game::Shared;

const ITEMS: &str = "minecraft:item";
const GLASS_BOTTLE: &str = "minecraft:glass_bottle";

impl PlayListener {
    pub(super) fn pour_bottle(
        &mut self,
        stack: &mut ItemStack,
        hit: BlockHit,
        commands: &Outbox,
        shared: &mut Shared,
        followups: &mut Vec<Followup>,
    ) -> Used {
        let level = &mut shared.world.levels[self.level];
        if !level.pour_water_bottle(hit.pos, hit.direction, stack) {
            return Used::Pass;
        }
        let mut effects = Vec::new();
        level.drain_events(&mut effects);
        self.apply_effects(commands, effects);
        let bottle = ItemStack::new(
            entry_id(ITEMS, GLASS_BOTTLE).expect("vanilla has glass bottles"),
            1,
            Patch::default(),
        );
        if let Filled::Kept(held) | Filled::Transformed(held) =
            self.filled_result(stack.clone(), bottle, commands, followups)
        {
            *stack = held;
        }
        Used::Success { to_self: false }
    }
}
