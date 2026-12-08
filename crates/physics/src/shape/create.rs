use std::borrow::Cow;

use super::grid::Grid;
use super::{EPSILON, ShapeData, VoxelShape};
use crate::aabb::Aabb;
use crate::java::round;

const MAX_BITS: i32 = 3;
const UPPER_LIMIT: f64 = 1.0000001;

pub fn box_shape(min: [f64; 3], max: [f64; 3]) -> VoxelShape {
    assert!(
        (0..3).all(|axis| min[axis].partial_cmp(&max[axis]) != Some(std::cmp::Ordering::Greater)),
        "The min values need to be smaller or equals to the max values"
    );
    create(min, max)
}

pub fn create(min: [f64; 3], max: [f64; 3]) -> VoxelShape {
    if (0..3).any(|axis| max[axis] - min[axis] < EPSILON) {
        return VoxelShape::empty();
    }
    let bits = [0, 1, 2].map(|axis| find_bits(min[axis], max[axis]));
    if bits.iter().any(|&bits| bits < 0) {
        return VoxelShape::of_data(ShapeData {
            coords: [0, 1, 2].map(|axis| Cow::Owned(vec![min[axis], max[axis]])),
            ranges: [false; 3],
            cube: false,
            sizes: [1; 3],
            full: Cow::Borrowed(&[1]),
            first: [0; 3],
            last: [1; 3],
            empty: false,
            boxes: Cow::Owned(vec![Aabb::new(min, max)]),
        });
    }
    if bits == [0; 3] {
        return VoxelShape::block();
    }
    let sizes = bits.map(|bits| 1 << bits);
    let low = [0, 1, 2].map(|axis| round(min[axis] * f64::from(sizes[axis])) as i32);
    let high = [0, 1, 2].map(|axis| round(max[axis] * f64::from(sizes[axis])) as i32);
    let mut grid = Grid::new(sizes);
    grid.first = low;
    grid.last = high;
    for x in low[0]..high[0] {
        for y in low[1]..high[1] {
            for z in low[2]..high[2] {
                grid.set([x, y, z]);
            }
        }
    }
    let coords = sizes.map(|size| {
        (0..=size)
            .map(|index| f64::from(index) / f64::from(size))
            .collect()
    });
    VoxelShape::of_data(grid.into_shape(coords, [true; 3], true))
}

pub(crate) fn find_bits(min: f64, max: f64) -> i32 {
    if min < -EPSILON || max > UPPER_LIMIT {
        return -1;
    }
    for bits in 0..=MAX_BITS {
        let intervals = f64::from(1 << bits);
        let scaled_min = min * intervals;
        let scaled_max = max * intervals;
        let found_min = (scaled_min - round(scaled_min) as f64).abs() < EPSILON * intervals;
        let found_max = (scaled_max - round(scaled_max) as f64).abs() < EPSILON * intervals;
        if found_min && found_max {
            return bits;
        }
    }
    -1
}
