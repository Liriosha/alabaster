use super::{EPSILON, VoxelShape};
use crate::java::gcd;

const MAX_CUBE_CELLS: i64 = 256;

pub(crate) struct Merger {
    pub(crate) coords: Vec<f64>,
    pub(crate) pairs: Vec<[i32; 2]>,
    pub(crate) cube: bool,
    pub(crate) range: bool,
}

impl Merger {
    pub(crate) fn size(&self) -> i32 {
        self.pairs.len() as i32 + 1
    }

    pub(crate) fn new(
        cost: i32,
        first: &VoxelShape,
        second: &VoxelShape,
        axis: usize,
        only_first: bool,
        only_second: bool,
    ) -> Merger {
        let first_size = first.data().coords[axis].len() - 1;
        let second_size = second.data().coords[axis].len() - 1;
        if first.is_point_range(axis) && second.is_point_range(axis) {
            let (first_size, second_size) = (first_size as i64, second_size as i64);
            let common = gcd(first_size, second_size);
            let size = first_size * (second_size / common);
            if i64::from(cost) * size <= MAX_CUBE_CELLS {
                let (first_div, second_div) = (first_size / common, second_size / common);
                return Merger {
                    coords: (0..=size).map(|index| index as f64 / size as f64).collect(),
                    pairs: (0..size)
                        .map(|index| [(index / second_div) as i32, (index / first_div) as i32])
                        .collect(),
                    cube: true,
                    range: true,
                };
            }
        }
        if first.coord(axis, first_size) < second.coord(axis, 0) - EPSILON {
            return Merger::non_overlapping(first, second, axis, false);
        }
        if second.coord(axis, second_size) < first.coord(axis, 0) - EPSILON {
            return Merger::non_overlapping(second, first, axis, true);
        }
        if first_size == second_size
            && first
                .coords(axis)
                .zip(second.coords(axis))
                .all(|(one, other)| one == other)
        {
            return Merger {
                coords: first.coords(axis).collect(),
                pairs: (0..first_size as i32).map(|index| [index, index]).collect(),
                cube: false,
                range: first.is_point_range(axis),
            };
        }
        Merger::indirect(first, second, axis, only_first, only_second)
    }

    fn non_overlapping(lower: &VoxelShape, upper: &VoxelShape, axis: usize, swap: bool) -> Merger {
        let lower_size = lower.data().coords[axis].len() as i32;
        let upper_size = upper.data().coords[axis].len() as i32;
        let mut pairs: Vec<[i32; 2]> = (0..lower_size).map(|index| [index, -1]).collect();
        pairs.extend((0..upper_size - 1).map(|index| [lower_size - 1, index]));
        if swap {
            pairs.iter_mut().for_each(|pair| pair.swap(0, 1));
        }
        Merger {
            coords: lower.coords(axis).chain(upper.coords(axis)).collect(),
            pairs,
            cube: false,
            range: false,
        }
    }

    fn indirect(
        first: &VoxelShape,
        second: &VoxelShape,
        axis: usize,
        only_first: bool,
        only_second: bool,
    ) -> Merger {
        let first_values: Vec<f64> = first.coords(axis).collect();
        let second_values: Vec<f64> = second.coords(axis).collect();
        let (first_size, second_size) = (first_values.len(), second_values.len());
        let mut coords: Vec<f64> = Vec::with_capacity(first_size + second_size);
        let mut pairs: Vec<[i32; 2]> = Vec::with_capacity(first_size + second_size);
        let (can_skip_first, can_skip_second) = (!only_first, !only_second);
        let (mut first_index, mut second_index) = (0, 0);
        let mut last = f64::NAN;
        loop {
            let first_done = first_index >= first_size;
            let second_done = second_index >= second_size;
            if first_done && second_done {
                break;
            }
            let chose_first = !first_done
                && (second_done
                    || first_values[first_index] < second_values[second_index] + EPSILON);
            if chose_first {
                first_index += 1;
                if can_skip_first && (second_index == 0 || second_done) {
                    continue;
                }
            } else {
                second_index += 1;
                if can_skip_second && (first_index == 0 || first_done) {
                    continue;
                }
            }
            let pair = [first_index as i32 - 1, second_index as i32 - 1];
            let next = if chose_first {
                first_values[first_index - 1]
            } else {
                second_values[second_index - 1]
            };
            if last >= next - EPSILON {
                *pairs
                    .last_mut()
                    .expect("a merged value exists once last is set") = pair;
            } else {
                pairs.push(pair);
                coords.push(next);
                last = next;
            }
        }
        if coords.len() <= 1 {
            return Merger {
                coords: vec![0.0],
                pairs: Vec::new(),
                cube: false,
                range: false,
            };
        }
        pairs.pop();
        Merger {
            coords,
            pairs,
            cube: false,
            range: false,
        }
    }
}
