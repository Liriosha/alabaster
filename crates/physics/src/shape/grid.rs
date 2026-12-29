use std::borrow::Cow;

use super::ShapeData;
use crate::aabb::Aabb;

pub(crate) struct Grid {
    pub(crate) sizes: [i32; 3],
    pub(crate) full: Vec<u64>,
    pub(crate) first: [i32; 3],
    pub(crate) last: [i32; 3],
}

impl Grid {
    pub(crate) fn new(sizes: [i32; 3]) -> Grid {
        let cells = (sizes[0] * sizes[1] * sizes[2]) as usize;
        Grid {
            sizes,
            full: vec![0; cells.div_ceil(64)],
            first: sizes,
            last: [0; 3],
        }
    }

    fn index(&self, [x, y, z]: [i32; 3]) -> usize {
        ((x * self.sizes[1] + y) * self.sizes[2] + z) as usize
    }

    pub(crate) fn set(&mut self, cell: [i32; 3]) {
        let index = self.index(cell);
        self.full[index / 64] |= 1 << (index % 64);
    }

    fn clear(&mut self, cell: [i32; 3]) {
        let index = self.index(cell);
        self.full[index / 64] &= !(1 << (index % 64));
    }

    fn get(&self, cell: [i32; 3]) -> bool {
        let index = self.index(cell);
        self.full[index / 64] >> (index % 64) & 1 == 1
    }

    fn is_full_wide(&self, cell: [i32; 3]) -> bool {
        (0..3).all(|axis| cell[axis] >= 0 && cell[axis] < self.sizes[axis]) && self.get(cell)
    }

    fn is_empty(&self) -> bool {
        self.full.iter().all(|word| *word == 0)
    }

    fn z_strip_full(&self, start: i32, end: i32, x: i32, y: i32) -> bool {
        x < self.sizes[0] && y < self.sizes[1] && (start..end).all(|z| self.get([x, y, z]))
    }

    fn clear_z_strip(&mut self, start: i32, end: i32, x: i32, y: i32) {
        for z in start..end {
            self.clear([x, y, z]);
        }
    }

    fn boxes(&self, coords: &[Vec<f64>; 3]) -> Vec<Aabb> {
        let mut left = Grid {
            sizes: self.sizes,
            full: self.full.clone(),
            first: self.first,
            last: self.last,
        };
        let [x_size, y_size, z_size] = self.sizes;
        let mut boxes = Vec::new();
        for y in 0..y_size {
            for x in 0..x_size {
                let mut start = -1;
                for z in 0..=z_size {
                    if left.is_full_wide([x, y, z]) {
                        if start == -1 {
                            start = z;
                        }
                        continue;
                    }
                    if start == -1 {
                        continue;
                    }
                    let (mut end_x, mut end_y) = (x, y);
                    left.clear_z_strip(start, z, x, y);
                    while left.z_strip_full(start, z, end_x + 1, y) {
                        left.clear_z_strip(start, z, end_x + 1, y);
                        end_x += 1;
                    }
                    while (x..=end_x).all(|column| left.z_strip_full(start, z, column, end_y + 1)) {
                        for column in x..=end_x {
                            left.clear_z_strip(start, z, column, end_y + 1);
                        }
                        end_y += 1;
                    }
                    let corner = |axis: usize, index: i32| coords[axis][index as usize];
                    boxes.push(Aabb::new(
                        [corner(0, x), corner(1, y), corner(2, start)],
                        [corner(0, end_x + 1), corner(1, end_y + 1), corner(2, z)],
                    ));
                    start = -1;
                }
            }
        }
        boxes
    }

    pub(crate) fn into_shape(
        self,
        coords: [Vec<f64>; 3],
        ranges: [bool; 3],
        cube: bool,
    ) -> ShapeData {
        let boxes = self.boxes(&coords);
        let empty = self.is_empty();
        ShapeData {
            coords: coords.map(Cow::Owned),
            ranges,
            cube,
            sizes: self.sizes,
            full: Cow::Owned(self.full),
            first: self.first,
            last: self.last,
            empty,
            boxes: Cow::Owned(boxes),
        }
    }
}
