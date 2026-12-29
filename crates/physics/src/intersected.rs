use crate::aabb::Aabb;
use crate::java::{floor, frac, sign};

const STILL: f32 = 1.0e-5;
const CORNER_MARGIN: f32 = 1.0e-5;
const SHAPE_MARGIN: f64 = 1.0e-7;
const VISITED_CAPACITY: usize = 32;

pub fn blocks_intersected_between(
    from: [f64; 3],
    to: [f64; 3],
    at_target: &Aabb,
    visit: &mut impl FnMut([i32; 3], i32, usize) -> bool,
    cursors: &mut Vec<[i32; 3]>,
) -> bool {
    let travel = [0, 1, 2].map(|axis| to[axis] - from[axis]);
    if length_squared(travel) < f64::from(STILL * STILL) {
        let (low, high) = (at_target.min.map(floor), at_target.max.map(floor));
        let cursor = open_cursor(cursors);
        for z in low[2]..=high[2] {
            for y in low[1]..=high[1] {
                for x in low[0]..=high[0] {
                    cursors[cursor] = [x, y, z];
                    if !visit([x, y, z], 0, cursor) {
                        return false;
                    }
                }
            }
        }
        return true;
    }
    let mut visited = Visited(Vec::with_capacity(VISITED_CAPACITY));
    let behind = at_target.moved(travel.map(|value| -value));
    let cursor = open_cursor(cursors);
    for pos in Corners::new(behind.min.map(floor), behind.max.map(floor), travel) {
        cursors[cursor] = pos;
        if !visit(pos, 0, cursor) {
            return false;
        }
        visited.insert(pos);
    }
    let Some(iterations) = collisions_along_travel(&mut visited, travel, at_target, visit, cursors)
    else {
        return false;
    };
    let cursor = open_cursor(cursors);
    for pos in Corners::new(at_target.min.map(floor), at_target.max.map(floor), travel) {
        cursors[cursor] = pos;
        if visited.insert(pos) && !visit(pos, iterations + 1, cursor) {
            return false;
        }
    }
    true
}

fn open_cursor(cursors: &mut Vec<[i32; 3]>) -> usize {
    cursors.push([0; 3]);
    cursors.len() - 1
}

pub fn collided_along_vector(
    area: &Aabb,
    vector: [f64; 3],
    parts: impl IntoIterator<Item = Aabb>,
) -> bool {
    let from = area.center();
    let to = [0, 1, 2].map(|axis| from[axis] + vector[axis]);
    let margin = [0, 1, 2].map(|axis| area.size_along(axis) * 0.5 - SHAPE_MARGIN);
    parts.into_iter().any(|part| {
        let inflated = part.inflate(margin);
        inflated.contains(to) || inflated.contains(from) || inflated.clip(from, to).is_some()
    })
}

pub fn axis_step_order(movement: [f64; 3]) -> [usize; 3] {
    if movement[0].abs() < movement[2].abs() {
        [1, 2, 0]
    } else {
        [1, 0, 2]
    }
}

fn collisions_along_travel(
    visited: &mut Visited,
    delta: [f64; 3],
    at_target: &Aabb,
    visit: &mut impl FnMut([i32; 3], i32, usize) -> bool,
    cursors: &mut Vec<[i32; 3]>,
) -> Option<i32> {
    let size = [0, 1, 2].map(|axis| at_target.size_along(axis));
    let corner = furthest_corner(delta);
    let center = at_target.center();
    let to_corner = [0, 1, 2].map(|axis| center[axis] + size[axis] * 0.5 * f64::from(corner[axis]));
    let from_corner = [0, 1, 2].map(|axis| to_corner[axis] - delta[axis]);
    let mut block = from_corner.map(floor);
    let signs = delta.map(sign);
    let t_delta = [0, 1, 2].map(|axis| {
        if signs[axis] == 0 {
            f64::MAX
        } else {
            f64::from(signs[axis]) / delta[axis]
        }
    });
    let mut t = [0, 1, 2].map(|axis| {
        let fraction = frac(from_corner[axis]);
        t_delta[axis]
            * if signs[axis] > 0 {
                1.0 - fraction
            } else {
                fraction
            }
    });
    let mut iterations = 0;
    while t[0] <= 1.0 || t[1] <= 1.0 || t[2] <= 1.0 {
        let axis = if t[0] < t[1] {
            if t[0] < t[2] { 0 } else { 2 }
        } else if t[1] < t[2] {
            1
        } else {
            2
        };
        block[axis] += signs[axis];
        t[axis] += t_delta[axis];
        let Some(hit) = Aabb::of_block(block).clip(from_corner, to_corner) else {
            continue;
        };
        iterations += 1;
        let opposite = [0, 1, 2].map(|axis| {
            let low = f64::from(block[axis] as f32 + CORNER_MARGIN);
            let high = f64::from(block[axis]) + 1.0 - f64::from(CORNER_MARGIN);
            let clamped = if hit[axis] < low {
                low
            } else {
                hit[axis].min(high)
            };
            floor(clamped - size[axis] * f64::from(corner[axis]))
        });
        let cursor = open_cursor(cursors);
        for pos in Corners::new(block, opposite, delta) {
            cursors[cursor] = pos;
            if visited.insert(pos) && !visit(pos, iterations, cursor) {
                return None;
            }
        }
    }
    Some(iterations)
}

fn furthest_corner(direction: [f64; 3]) -> [i32; 3] {
    let dots = direction.map(f64::abs);
    let [x, y, z] = direction.map(|value| if value >= 0.0 { 1 } else { -1 });
    if dots[0] <= dots[1] && dots[0] <= dots[2] {
        [-x, -z, y]
    } else if dots[1] <= dots[2] {
        [z, -y, -x]
    } else {
        [-y, x, -z]
    }
}

fn length_squared(vector: [f64; 3]) -> f64 {
    vector[0] * vector[0] + vector[1] * vector[1] + vector[2] * vector[2]
}

struct Visited(Vec<[i32; 3]>);

impl Visited {
    fn insert(&mut self, pos: [i32; 3]) -> bool {
        if self.0.contains(&pos) {
            return false;
        }
        self.0.push(pos);
        true
    }
}

struct Corners {
    start: [i32; 3],
    steps: [i32; 3],
    order: [usize; 3],
    max: [i32; 3],
    index: [i32; 3],
    done: bool,
}

impl Corners {
    fn new(first: [i32; 3], second: [i32; 3], direction: [f64; 3]) -> Corners {
        let low = [0, 1, 2].map(|axis| first[axis].min(second[axis]));
        let high = [0, 1, 2].map(|axis| first[axis].max(second[axis]));
        let order = axis_step_order(direction);
        Corners {
            start: [0, 1, 2].map(|axis| {
                if direction[axis] >= 0.0 {
                    low[axis]
                } else {
                    high[axis]
                }
            }),
            steps: direction.map(|value| if value >= 0.0 { 1 } else { -1 }),
            order,
            max: order.map(|axis| high[axis] - low[axis]),
            index: [0; 3],
            done: false,
        }
    }
}

impl Iterator for Corners {
    type Item = [i32; 3];

    fn next(&mut self) -> Option<[i32; 3]> {
        if self.done {
            return None;
        }
        let mut pos = self.start;
        for (slot, &axis) in self.order.iter().enumerate() {
            pos[axis] += self.steps[axis] * self.index[slot];
        }
        if self.index[2] < self.max[2] {
            self.index[2] += 1;
        } else if self.index[1] < self.max[1] {
            self.index[1] += 1;
            self.index[2] = 0;
        } else if self.index[0] < self.max[0] {
            self.index[0] += 1;
            self.index[1] = 0;
            self.index[2] = 0;
        } else {
            self.done = true;
        }
        Some(pos)
    }
}
