use calcite_data::Direction;
use calcite_items::{EquipmentSlot, ItemStack};
use calcite_protocol::play::BlockHit;

use super::super::PlayListener;
use super::super::block_item::Used;
use super::{Held, Swing, UseOrigin, UseResult};
use crate::world::clip::ClipFluid;

impl PlayListener {
    pub(super) fn place_on_water(
        &mut self,
        stack: &mut ItemStack,
        slot: EquipmentSlot,
        origin: &mut UseOrigin,
    ) -> UseResult {
        let clipped = self.pov_hit(origin.shared, ClipFluid::SourceOnly);
        let above = Direction::Up.relative(clipped.pos);
        let cursor = [0, 1, 2].map(|axis| (clipped.location[axis] - f64::from(above[axis])) as f32);
        let hit = BlockHit {
            pos: above,
            direction: clipped.direction,
            cursor,
            inside: clipped.inside,
            world_border: clipped.world_border,
        };
        match self.use_block_item_on(
            stack,
            hit,
            (slot, origin.blockers),
            origin.commands,
            origin.shared,
            origin.scores,
        ) {
            Used::Success { to_self: false } => UseResult::Success {
                swing: Swing::Predicted,
                held: Held::Same,
            },
            Used::Success { to_self: true } => UseResult::Success {
                swing: Swing::Server,
                held: Held::Same,
            },
            Used::Consume => UseResult::CONSUME,
            Used::Fail => UseResult::Fail,
            Used::Pass => UseResult::Pass,
        }
    }
}
