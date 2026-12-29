use super::grid::Grid;
use super::merge::Merger;
use super::{EPSILON, VoxelShape};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BooleanOp(u8);

impl BooleanOp {
    pub const FALSE: BooleanOp = BooleanOp(0);
    pub const NOT_OR: BooleanOp = BooleanOp(1);
    pub const ONLY_SECOND: BooleanOp = BooleanOp(2);
    pub const NOT_FIRST: BooleanOp = BooleanOp(3);
    pub const ONLY_FIRST: BooleanOp = BooleanOp(4);
    pub const NOT_SECOND: BooleanOp = BooleanOp(5);
    pub const NOT_SAME: BooleanOp = BooleanOp(6);
    pub const NOT_AND: BooleanOp = BooleanOp(7);
    pub const AND: BooleanOp = BooleanOp(8);
    pub const SAME: BooleanOp = BooleanOp(9);
    pub const SECOND: BooleanOp = BooleanOp(10);
    pub const CAUSES: BooleanOp = BooleanOp(11);
    pub const FIRST: BooleanOp = BooleanOp(12);
    pub const CAUSED_BY: BooleanOp = BooleanOp(13);
    pub const OR: BooleanOp = BooleanOp(14);
    pub const TRUE: BooleanOp = BooleanOp(15);

    pub fn apply(self, first: bool, second: bool) -> bool {
        self.0 >> (u8::from(first) * 2 + u8::from(second)) & 1 == 1
    }
}

pub fn or(first: &VoxelShape, second: &VoxelShape) -> VoxelShape {
    join(first, second, BooleanOp::OR)
}

pub fn join(first: &VoxelShape, second: &VoxelShape, op: BooleanOp) -> VoxelShape {
    join_unoptimized(first, second, op).optimize()
}

pub fn join_unoptimized(first: &VoxelShape, second: &VoxelShape, op: BooleanOp) -> VoxelShape {
    assert!(
        !op.apply(false, false),
        "a join can't fill the space outside both shapes"
    );
    if first.same(second) {
        return if op.apply(true, true) {
            first.clone()
        } else {
            VoxelShape::empty()
        };
    }
    let only_first = op.apply(true, false);
    let only_second = op.apply(false, true);
    if first.is_empty() {
        return if only_second {
            second.clone()
        } else {
            VoxelShape::empty()
        };
    }
    if second.is_empty() {
        return if only_first {
            first.clone()
        } else {
            VoxelShape::empty()
        };
    }
    let [x, y, z] = mergers(first, second, only_first, only_second);
    let mut grid = Grid::new([x.size() - 1, y.size() - 1, z.size() - 1]);
    let mut low = [i32::MAX; 3];
    let mut high = [i32::MIN; 3];
    for (x_result, &[x_first, x_second]) in x.pairs.iter().enumerate() {
        let mut slice = false;
        for (y_result, &[y_first, y_second]) in y.pairs.iter().enumerate() {
            let mut column = false;
            for (z_result, &[z_first, z_second]) in z.pairs.iter().enumerate() {
                if op.apply(
                    first.is_full_wide([x_first, y_first, z_first]),
                    second.is_full_wide([x_second, y_second, z_second]),
                ) {
                    grid.set([x_result as i32, y_result as i32, z_result as i32]);
                    low[2] = low[2].min(z_result as i32);
                    high[2] = high[2].max(z_result as i32);
                    column = true;
                }
            }
            if column {
                low[1] = low[1].min(y_result as i32);
                high[1] = high[1].max(y_result as i32);
                slice = true;
            }
        }
        if slice {
            low[0] = low[0].min(x_result as i32);
            high[0] = high[0].max(x_result as i32);
        }
    }
    grid.first = low;
    grid.last = high.map(|value| value.wrapping_add(1));
    let cube = x.cube && y.cube && z.cube;
    let ranges = [x.range, y.range, z.range];
    VoxelShape::of_data(grid.into_shape(
        [x.coords, y.coords, z.coords],
        if cube { [true; 3] } else { ranges },
        cube,
    ))
}

pub fn join_is_not_empty(first: &VoxelShape, second: &VoxelShape, op: BooleanOp) -> bool {
    assert!(
        !op.apply(false, false),
        "a join can't fill the space outside both shapes"
    );
    let (first_empty, second_empty) = (first.is_empty(), second.is_empty());
    if first_empty || second_empty {
        return op.apply(!first_empty, !second_empty);
    }
    if first.same(second) {
        return op.apply(true, true);
    }
    let only_first = op.apply(true, false);
    let only_second = op.apply(false, true);
    for axis in 0..3 {
        if first.max(axis) < second.min(axis) - EPSILON
            || second.max(axis) < first.min(axis) - EPSILON
        {
            return only_first || only_second;
        }
    }
    let [x, y, z] = mergers(first, second, only_first, only_second);
    x.pairs.iter().any(|&[x_first, x_second]| {
        y.pairs.iter().any(|&[y_first, y_second]| {
            z.pairs.iter().any(|&[z_first, z_second]| {
                op.apply(
                    first.is_full_wide([x_first, y_first, z_first]),
                    second.is_full_wide([x_second, y_second, z_second]),
                )
            })
        })
    })
}

fn mergers(
    first: &VoxelShape,
    second: &VoxelShape,
    only_first: bool,
    only_second: bool,
) -> [Merger; 3] {
    let x = Merger::new(1, first, second, 0, only_first, only_second);
    let y = Merger::new(x.size() - 1, first, second, 1, only_first, only_second);
    let z = Merger::new(
        (x.size() - 1) * (y.size() - 1),
        first,
        second,
        2,
        only_first,
        only_second,
    );
    [x, y, z]
}
