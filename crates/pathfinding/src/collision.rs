use calcite_data::BlockState;
use calcite_physics::{
    Aabb, BlockEntityShape, BlockGetter, CollisionContext, CollisionGetter, no_block_collision,
};

use crate::world::PathWorld;

pub(crate) struct PathView<'a, W: PathWorld>(pub &'a W);

impl<W: PathWorld> Clone for PathView<'_, W> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<W: PathWorld> Copy for PathView<'_, W> {}

impl<W: PathWorld> BlockGetter for PathView<'_, W> {
    fn block_state(&self, [x, y, z]: [i32; 3]) -> BlockState {
        self.0.block_state(x, y, z)
    }

    fn block_entity_shape(&self, pos: [i32; 3]) -> Option<BlockEntityShape> {
        self.0.block_entity_shape(pos)
    }
}

impl<W: PathWorld> CollisionGetter for PathView<'_, W> {
    type Chunk = Self;

    fn chunk_for_collisions(&self, _chunk_x: i32, _chunk_z: i32) -> Option<Self> {
        Some(*self)
    }
}

pub fn has_block_collision(
    world: &impl PathWorld,
    context: &CollisionContext,
    area: &Aabb,
) -> bool {
    !no_block_collision(PathView(world), context, *area)
}
