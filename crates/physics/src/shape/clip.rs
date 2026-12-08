use super::{EPSILON, VoxelShape};
use crate::aabb::{Aabb, clip_direction};
use crate::hit::BlockHitResult;
use crate::vec::{add, approximate_nearest, length_squared, scale, subtract};

const TEST_STEP: f64 = 0.001;

impl VoxelShape {
    pub fn clip(&self, from: [f64; 3], to: [f64; 3], pos: [i32; 3]) -> Option<BlockHitResult> {
        if self.is_empty() {
            return None;
        }
        let delta = subtract(to, from);
        if length_squared(delta) < EPSILON {
            return None;
        }
        let test = add(from, scale(delta, TEST_STEP));
        let cell = [0, 1, 2].map(|axis| self.find_index(axis, test[axis] - f64::from(pos[axis])));
        if self.is_full_wide(cell) {
            return Some(BlockHitResult::hit(
                test,
                approximate_nearest(delta).opposite(),
                pos,
                true,
            ));
        }
        clip_boxes(self.boxes(), from, to, pos)
    }
}

fn clip_boxes(
    boxes: impl Iterator<Item = Aabb>,
    from: [f64; 3],
    to: [f64; 3],
    pos: [i32; 3],
) -> Option<BlockHitResult> {
    let mut scale_reached = 1.0;
    let mut direction = None;
    let delta = subtract(to, from);
    for part in boxes {
        direction = clip_direction(
            &part.moved_to_block(pos),
            from,
            &mut scale_reached,
            direction,
            delta,
        );
    }
    let direction = direction?;
    Some(BlockHitResult::hit(
        add(from, scale(delta, scale_reached)),
        direction,
        pos,
        false,
    ))
}
