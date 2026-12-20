use calcite_physics::{
    Aabb, BlockCollisions, BooleanOp, CollisionContext, VoxelShape, create, join, or,
};

use super::level::LoadedLevel;
use crate::world::Level;
use crate::world::interaction::box_within_bounds;

pub fn free_position(
    level: &Level,
    context: &CollisionContext,
    allowed: &Aabb,
    preferred: [f64; 3],
    size: [f64; 3],
) -> Option<[f64; 3]> {
    let allowed = create(allowed.min, allowed.max);
    if allowed.is_empty() {
        return None;
    }
    let search = allowed.bounds().inflate(size);
    let half = size.map(|axis| axis / 2.0);
    let mut expanded = VoxelShape::empty();
    for (_, shape) in BlockCollisions::new(LoadedLevel(level), context, search) {
        if !box_within_bounds(&level.border, &shape.bounds()) {
            continue;
        }
        for area in shape.boxes() {
            let grown = area.inflate(half);
            expanded = or(&expanded, &create(grown.min, grown.max));
        }
    }
    join(&allowed, &expanded, BooleanOp::ONLY_FIRST).closest_point_to(preferred)
}
