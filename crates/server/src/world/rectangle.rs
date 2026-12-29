use super::blocks::Pos;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FoundRectangle {
    pub min_corner: Pos,
    pub axis1_size: i32,
    pub axis2_size: i32,
}

#[derive(Clone, Copy)]
struct Bounds {
    min: i32,
    max: i32,
}

fn moved(pos: Pos, axis: usize, distance: i32) -> Pos {
    let mut moved = pos;
    moved[axis] += distance;
    moved
}

fn limit(test: &impl Fn(Pos) -> bool, start: Pos, axis: usize, step: i32, max: i32) -> i32 {
    let mut found = 0;
    while found < max && test(moved(start, axis, step * (found + 1))) {
        found += 1;
    }
    found
}

pub fn largest_rectangle_around(
    center: Pos,
    (axis1, limit1): (usize, i32),
    (axis2, limit2): (usize, i32),
    test: impl Fn(Pos) -> bool,
) -> FoundRectangle {
    let negative1 = limit(&test, center, axis1, -1, limit1);
    let positive1 = limit(&test, center, axis1, 1, limit1);
    let center_index1 = negative1 as usize;
    let mut bounds = vec![Bounds { min: 0, max: 0 }; center_index1 + 1 + positive1 as usize];
    bounds[center_index1] = Bounds {
        min: limit(&test, center, axis2, -1, limit2),
        max: limit(&test, center, axis2, 1, limit2),
    };
    let center_index2 = bounds[center_index1].min;
    for i in 1..=negative1 {
        let last = bounds[center_index1 - (i as usize - 1)];
        let row = moved(center, axis1, -i);
        bounds[center_index1 - i as usize] = Bounds {
            min: limit(&test, row, axis2, -1, last.min),
            max: limit(&test, row, axis2, 1, last.max),
        };
    }
    for i in 1..=positive1 {
        let last = bounds[center_index1 + i as usize - 1];
        let row = moved(center, axis1, i);
        bounds[center_index1 + i as usize] = Bounds {
            min: limit(&test, row, axis2, -1, last.min),
            max: limit(&test, row, axis2, 1, last.max),
        };
    }
    let (mut min1, mut min2, mut size1, mut size2) = (0, 0, 0, 0);
    let mut columns = vec![0; bounds.len()];
    for i2 in (0..=center_index2).rev() {
        for (column, found) in columns.iter_mut().zip(&bounds) {
            let (low, high) = (center_index2 - found.min, center_index2 + found.max);
            *column = if i2 >= low && i2 <= high {
                high + 1 - i2
            } else {
                0
            };
        }
        let (along, height) = max_rectangle_location(&columns);
        let new_size1 = 1 + along.max - along.min;
        if new_size1 * height > size1 * size2 {
            min1 = along.min;
            min2 = i2;
            size1 = new_size1;
            size2 = height;
        }
    }
    let corner = moved(
        moved(center, axis1, min1 - center_index1 as i32),
        axis2,
        min2 - center_index2,
    );
    FoundRectangle {
        min_corner: corner,
        axis1_size: size1,
        axis2_size: size2,
    }
}

fn max_rectangle_location(columns: &[i32]) -> (Bounds, i32) {
    let (mut max_start, mut max_end, mut max_height) = (0, 0, 0);
    let mut stack = vec![0usize];
    for column in 1..=columns.len() {
        let height = if column == columns.len() {
            0
        } else {
            columns[column]
        };
        while let Some(&top) = stack.last() {
            let stack_height = columns[top];
            if height >= stack_height {
                stack.push(column);
                break;
            }
            stack.pop();
            let start = stack.last().map_or(0, |&below| below + 1);
            if stack_height * (column - start) as i32 > max_height * (max_end - max_start) as i32 {
                max_end = column;
                max_start = start;
                max_height = stack_height;
            }
        }
        if stack.is_empty() {
            stack.push(column);
        }
    }
    (
        Bounds {
            min: max_start as i32,
            max: max_end as i32 - 1,
        },
        max_height,
    )
}
