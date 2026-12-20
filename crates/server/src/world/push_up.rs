use calcite_data::BlockState;
use calcite_physics::{BooleanOp, CollisionContext, VoxelShape, join_unoptimized};

use super::Level;
use super::blocks::Pos;
use super::interaction::Effect;

impl Level {
    pub fn push_entities_up(&mut self, old: BlockState, new: BlockState, pos: Pos) {
        if let Some(grown) = self.grown_shape(old, new, pos) {
            self.queue_effect(Effect::PushUp(Box::new(grown)));
        }
    }

    pub fn grown_shape(&self, old: BlockState, new: BlockState, pos: Pos) -> Option<VoxelShape> {
        let context = CollisionContext::empty();
        let before = context.collision_shape(old, self, pos);
        let after = context.collision_shape(new, self, pos);
        let grown: VoxelShape =
            join_unoptimized(&before, &after, BooleanOp::ONLY_SECOND).moved_to_block(pos);
        (!grown.is_empty()).then_some(grown)
    }
}
