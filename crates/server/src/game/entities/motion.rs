use calcite_java::mth::floor;
use calcite_random::RandomSource;
use calcite_worldgen::feature::LevelReader;

use super::entity::Entity;
use crate::world::World;

const ESCAPES: [(usize, i32); 5] = [(2, -1), (2, 1), (0, -1), (0, 1), (1, 1)];
const UP: (usize, i32) = (1, 1);
const MIN_SPEED: f32 = 0.1;
const SPEED_SPREAD: f32 = 0.2;
const KEPT_MOTION: f64 = 0.75;

pub fn move_towards_closest_space(
    entity: &mut Entity,
    world: &World,
    level: usize,
    position: [f64; 3],
) {
    let block = position.map(floor);
    let offset: [f64; 3] = std::array::from_fn(|axis| position[axis] - f64::from(block[axis]));
    let mut closest = (UP, f64::MAX);
    for (axis, step) in ESCAPES {
        let mut neighbor = block;
        neighbor[axis] += step;
        if world.levels[level]
            .collision_shape_full_block(world.block_state(level, neighbor), neighbor)
        {
            continue;
        }
        let distance = if step > 0 {
            1.0 - offset[axis]
        } else {
            offset[axis]
        };
        if distance < closest.1 {
            closest = ((axis, step), distance);
        }
    }
    let ((axis, step), _) = closest;
    let speed = entity.random.next_float() * SPEED_SPREAD + MIN_SPEED;
    let mut delta = entity.body.delta.map(|value| value * KEPT_MOTION);
    delta[axis] = f64::from(step as f32 * speed);
    entity.body.delta = delta;
}
