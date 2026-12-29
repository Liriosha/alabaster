use calcite_data::Direction;
use calcite_java::mth::floor;
use calcite_random::RandomSource;

use crate::feature::blocks::offset;
use crate::feature::level::FeatureLevel;
use crate::feature::tree::Grower;
use crate::feature::tree::trunk::Attachment;

const TRUNK_HEIGHT_SCALE: f64 = 0.618;
const BRANCH_SLOPE: f64 = 0.381;
const BRANCH_LENGTH_MAGIC: f64 = 0.328;
const LIMB_HEIGHT: i32 = 5;

struct Cluster {
    position: [i32; 3],
    branch_base: i32,
}

fn float_floor(value: f32) -> i32 {
    floor(f64::from(value))
}

fn tree_shape(height: i32, y: i32) -> f32 {
    if (y as f32) < height as f32 * 0.3 {
        return -1.0;
    }
    let radius = height as f32 / 2.0;
    let adjacent = radius - y as f32;
    let mut distance = (radius * radius - adjacent * adjacent).sqrt();
    if adjacent == 0.0 {
        distance = radius;
    } else if adjacent.abs() >= radius {
        return 0.0;
    }
    distance * 0.5
}

fn keeps_branch(height: i32, local_y: i32) -> bool {
    f64::from(local_y) >= f64::from(height) * 0.2
}

fn log_axis(start: [i32; 3], position: [i32; 3]) -> Direction {
    let x = (position[0] - start[0]).abs();
    let z = (position[2] - start[2]).abs();
    let longest = x.max(z);
    if longest == 0 {
        Direction::Up
    } else if x == longest {
        Direction::East
    } else {
        Direction::South
    }
}

impl<L: FeatureLevel> Grower<'_, L> {
    fn make_limb(&mut self, start: [i32; 3], end: [i32; 3], place: bool) -> bool {
        if !place && start == end {
            return true;
        }
        let delta: [i32; 3] = std::array::from_fn(|axis| end[axis] - start[axis]);
        let steps = delta
            .iter()
            .map(|value| value.abs())
            .max()
            .expect("three axes");
        let step = delta.map(|value| value as f32 / steps as f32);
        for index in 0..=steps {
            let moved = step.map(|value| float_floor(0.5 + index as f32 * value));
            let position = offset(start, moved[0], moved[1], moved[2]);
            if place {
                let axis = log_axis(start, position);
                self.place_log(position, Some(axis));
            } else if !self.def.trunk.is_free(self.level.block(position)) {
                return false;
            }
        }
        true
    }
}

pub fn place<L: FeatureLevel>(
    tree: &mut Grower<L>,
    tree_height: i32,
    origin: [i32; 3],
) -> Vec<Attachment> {
    let height = tree_height + 2;
    let trunk_height = floor(f64::from(height) * TRUNK_HEIGHT_SCALE);
    tree.place_below_trunk(offset(origin, 0, -1, 0));
    let trunk_top = origin[1] + trunk_height;
    let mut relative_y = height - 5;
    let mut clusters = vec![Cluster {
        position: offset(origin, 0, relative_y, 0),
        branch_base: trunk_top,
    }];
    while relative_y >= 0 {
        let shape = tree_shape(height, relative_y);
        if shape >= 0.0 {
            let radius =
                f64::from(shape) * (f64::from(tree.random.next_float()) + BRANCH_LENGTH_MAGIC);
            let angle = f64::from(tree.random.next_float() * 2.0) * std::f64::consts::PI;
            let x = radius * calcite_math::sin(angle) + 0.5;
            let z = radius * calcite_math::cos(angle) + 0.5;
            let check_start = offset(origin, floor(x), relative_y - 1, floor(z));
            if tree.make_limb(check_start, offset(check_start, 0, LIMB_HEIGHT, 0), false) {
                let dx = origin[0] - check_start[0];
                let dz = origin[2] - check_start[2];
                let branch_height =
                    f64::from(check_start[1]) - f64::from(dx * dx + dz * dz).sqrt() * BRANCH_SLOPE;
                let branch_top = if branch_height > f64::from(trunk_top) {
                    trunk_top
                } else {
                    branch_height as i32
                };
                let base = [origin[0], branch_top, origin[2]];
                if tree.make_limb(base, check_start, false) {
                    clusters.push(Cluster {
                        position: check_start,
                        branch_base: branch_top,
                    });
                }
            }
        }
        relative_y -= 1;
    }
    tree.make_limb(origin, offset(origin, 0, trunk_height, 0), true);
    for cluster in &clusters {
        let base = [origin[0], cluster.branch_base, origin[2]];
        if base != cluster.position && keeps_branch(height, cluster.branch_base - origin[1]) {
            tree.make_limb(base, cluster.position, true);
        }
    }
    clusters
        .iter()
        .filter(|cluster| keeps_branch(height, cluster.branch_base - origin[1]))
        .map(|cluster| Attachment::new(cluster.position, 0, false))
        .collect()
}
