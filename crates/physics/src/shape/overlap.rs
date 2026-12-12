use std::cell::OnceCell;
use std::cmp::Ordering;

use super::create::find_bits;
use super::join::{BooleanOp, join_is_not_empty};
use super::{EPSILON, VoxelShape};
use crate::aabb::Aabb;

const CAPACITY: usize = 40;

pub struct BoxShape {
    area: Aabb,
    shape: OnceCell<VoxelShape>,
    plain: bool,
}

impl BoxShape {
    pub fn new(area: Aabb) -> BoxShape {
        let sized = (0..3).all(|axis| {
            (area.max[axis] - area.min[axis]).partial_cmp(&EPSILON) != Some(Ordering::Less)
        });
        let plain = sized && (0..3).any(|axis| find_bits(area.min[axis], area.max[axis]) < 0);
        BoxShape {
            area,
            shape: OnceCell::new(),
            plain,
        }
    }

    pub fn area(&self) -> &Aabb {
        &self.area
    }

    pub fn shape(&self) -> &VoxelShape {
        self.shape
            .get_or_init(|| super::create(self.area.min, self.area.max))
    }

    pub fn overlaps(&self, other: &VoxelShape) -> bool {
        if !self.plain || !other.moved || other.is_empty() {
            return join_is_not_empty(other, self.shape(), BooleanOp::AND);
        }
        for axis in 0..3 {
            if other.max(axis) < self.area.min[axis] - EPSILON
                || self.area.max[axis] < other.min(axis) - EPSILON
            {
                return false;
            }
        }
        let mut cells = [[0; CAPACITY]; 3];
        let mut counts = [0; 3];
        for axis in 0..3 {
            match inside_cells(
                other,
                axis,
                [self.area.min[axis], self.area.max[axis]],
                &mut cells[axis],
            ) {
                Some(count) => counts[axis] = count,
                None => return join_is_not_empty(other, self.shape(), BooleanOp::AND),
            }
        }
        cells[0][..counts[0]].iter().any(|&x| {
            cells[1][..counts[1]].iter().any(|&y| {
                cells[2][..counts[2]]
                    .iter()
                    .any(|&z| other.is_full_wide([x, y, z]))
            })
        })
    }
}

fn inside_cells(
    shape: &VoxelShape,
    axis: usize,
    area: [f64; 2],
    cells: &mut [i32; CAPACITY],
) -> Option<usize> {
    let size = shape.data().coords[axis].len();
    if size + 2 > CAPACITY {
        return None;
    }
    let mut pairs = [[0i32; 2]; CAPACITY];
    let mut count = 0;
    let (mut first, mut second) = (0, 0);
    let mut last = f64::NAN;
    loop {
        let first_done = first >= size;
        let second_done = second >= area.len();
        if first_done && second_done {
            break;
        }
        let chose_first =
            !first_done && (second_done || shape.coord(axis, first) < area[second] + EPSILON);
        if chose_first {
            first += 1;
            if second == 0 || second_done {
                continue;
            }
        } else {
            second += 1;
            if first == 0 || first_done {
                continue;
            }
        }
        let pair = [first as i32 - 1, second as i32 - 1];
        let next = if chose_first {
            shape.coord(axis, first - 1)
        } else {
            area[second - 1]
        };
        if last >= next - EPSILON {
            pairs[count - 1] = pair;
        } else {
            pairs[count] = pair;
            count += 1;
            last = next;
        }
    }
    let mut inside = 0;
    for &[cell, box_cell] in &pairs[..count.max(1) - 1] {
        if box_cell == 0 {
            cells[inside] = cell;
            inside += 1;
        }
    }
    Some(inside)
}
