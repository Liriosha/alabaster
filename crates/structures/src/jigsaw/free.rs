use crate::geometry::BoundingBox;

pub struct FreeSpace {
    base: Option<[[i32; 2]; 3]>,
    removed: Vec<BoundingBox>,
}

impl FreeSpace {
    pub fn new(min: [i32; 3], max: [i32; 3]) -> FreeSpace {
        let base = std::array::from_fn(|axis| [min[axis].min(max[axis]), min[axis].max(max[axis])]);
        let empty = base.iter().any(|[low, high]| low == high);
        FreeSpace {
            base: (!empty).then_some(base),
            removed: Vec::new(),
        }
    }

    pub fn of(bb: &BoundingBox) -> FreeSpace {
        FreeSpace::new(
            [bb.min_x, bb.min_y, bb.min_z],
            [bb.max_x + 1, bb.max_y + 1, bb.max_z + 1],
        )
    }

    pub fn fits(&self, bb: &BoundingBox) -> bool {
        let Some(base) = self.base else {
            return false;
        };
        let min = [bb.min_x, bb.min_y, bb.min_z];
        let max = [bb.max_x + 1, bb.max_y + 1, bb.max_z + 1];
        (0..3).all(|axis| min[axis] >= base[axis][0] && max[axis] <= base[axis][1])
            && !self.removed.iter().any(|removed| removed.intersects(bb))
    }

    pub fn remove(&mut self, bb: BoundingBox) {
        if self.base.is_some() {
            self.removed.push(bb);
        }
    }
}
