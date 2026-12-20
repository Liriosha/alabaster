use super::{BooleanOp, VoxelShape, box_shape, join_is_not_empty, or};

const FACE_PROBE_HIGH: f64 = 0.9999999;
const FACE_PROBE_LOW: f64 = 1.0e-7;
const CUBE_LIKE_TOLERANCE: f64 = 1.0e-7;

impl VoxelShape {
    pub fn is_face_full(&self, axis: usize, positive: bool) -> bool {
        !join_is_not_empty(
            &VoxelShape::block(),
            &self.face_shape(axis, positive),
            BooleanOp::NOT_SAME,
        )
    }

    pub fn face_shape(&self, axis: usize, positive: bool) -> VoxelShape {
        if self.is_empty() || self.is_block() || self.cube_like_along(axis) {
            return self.clone();
        }
        let index = self.find_index(
            axis,
            if positive {
                FACE_PROBE_HIGH
            } else {
                FACE_PROBE_LOW
            },
        );
        if index < 0 || index >= self.size(axis) {
            return VoxelShape::empty();
        }
        let (first, second) = match axis {
            0 => (1, 2),
            1 => (0, 2),
            _ => (0, 1),
        };
        let mut face = VoxelShape::empty();
        for i in 0..self.size(first) {
            for j in 0..self.size(second) {
                let mut cell = [index; 3];
                cell[first] = i;
                cell[second] = j;
                if !self.is_full_wide(cell) {
                    continue;
                }
                let (mut min, mut max) = ([0.0; 3], [1.0; 3]);
                for (side, at) in [(first, i as usize), (second, j as usize)] {
                    min[side] = self.coord(side, at);
                    max[side] = self.coord(side, at + 1);
                }
                face = or(&face, &box_shape(min, max));
            }
        }
        face
    }

    fn cube_like_along(&self, axis: usize) -> bool {
        self.size(axis) == 1
            && self.coord(axis, 0).abs() <= CUBE_LIKE_TOLERANCE
            && (self.coord(axis, 1) - 1.0).abs() <= CUBE_LIKE_TOLERANCE
    }
}
