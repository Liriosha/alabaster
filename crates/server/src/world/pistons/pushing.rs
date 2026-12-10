use std::sync::LazyLock;

use calcite_data::{Block, BlockState, Direction};
use calcite_physics::{Aabb, CollisionContext, VoxelShape, collision_shape};

use super::super::Level;
use super::super::block_entities::MovingPiston;
use super::super::blocks::{Pos, named};
use super::super::interaction::{facing, with, with_bool};
use super::resolver::is_piston;
use super::{FACING, PISTON_HEAD, TYPE, is_sticky_piston, kind_of};

const PUSH_OFFSET: f64 = 0.01;
const SHORT_HEAD: f32 = 0.25;
const STICKY_TOP: f64 = 1.500_001_000_000_000_1;
const SHORT: &str = "short";

static SLIME: LazyLock<Block> = LazyLock::new(|| named("minecraft:slime_block"));
static HONEY: LazyLock<Block> = LazyLock::new(|| named("minecraft:honey_block"));

#[derive(Clone, Debug)]
pub struct PistonStep {
    pub pos: Pos,
    pub piston: MovingPiston,
    pub new_progress: f32,
}

pub struct Shove {
    pub area: Aabb,
    pub bounces: bool,
    boxes: Vec<Aabb>,
}

pub struct Stuck {
    pub on_ground: bool,
    pub supported_here: bool,
    pub position: [f64; 3],
}

impl PistonStep {
    pub fn movement(&self) -> Direction {
        self.piston.movement()
    }

    pub fn delta_progress(&self) -> f64 {
        f64::from(self.new_progress - self.piston.progress)
    }

    pub fn fixes_base(&self) -> bool {
        !self.piston.extending && self.piston.source
    }

    pub fn shove(&self, level: &Level) -> Option<Shove> {
        let shape = self.shape_of(level, self.collision_related_state());
        if shape.is_empty() {
            return None;
        }
        let bounds = self.moved_by_progress(&shape.bounds());
        let (movement, delta) = (self.movement(), self.delta_progress());
        let boxes = shape
            .boxes()
            .map(|area| movement_area(&self.moved_by_progress(&area), movement, delta))
            .collect();
        Some(Shove {
            area: movement_area(&bounds, movement, delta).minmax(&bounds),
            bounces: self.piston.moved.block() == *SLIME,
            boxes,
        })
    }

    pub fn shove_distance(&self, shove: &Shove, entity: &Aabb) -> Option<f64> {
        let (movement, delta_progress) = (self.movement(), self.delta_progress());
        let mut delta: f64 = 0.0;
        for moving in &shove.boxes {
            if moving.intersects(entity) {
                delta = delta.max(movement_into(moving, movement, entity));
                if delta >= delta_progress {
                    break;
                }
            }
        }
        (delta > 0.0).then(|| delta.min(delta_progress) + PUSH_OFFSET)
    }

    pub fn base_fix(&self, entity: &Aabb) -> Option<f64> {
        let [x, y, z] = self.pos.map(f64::from);
        let base = Aabb::new([x, y, z], [x + 1.0, y + 1.0, z + 1.0]);
        if !entity.intersects(&base) {
            return None;
        }
        let opposite = self.movement().opposite();
        let delta = movement_into(&base, opposite, entity) + PUSH_OFFSET;
        let intersected = movement_into(&base, opposite, &entity.intersect(&base)) + PUSH_OFFSET;
        ((delta - intersected).abs() < PUSH_OFFSET)
            .then(|| delta.min(self.delta_progress()) + PUSH_OFFSET)
    }

    pub fn sticky_area(&self, level: &Level) -> Option<Aabb> {
        if self.piston.moved.block() != *HONEY || !self.movement().is_horizontal() {
            return None;
        }
        let top = self.shape_of(level, self.piston.moved).max(1);
        Some(self.moved_by_progress(&Aabb::new([0.0, top, 0.0], [1.0, STICKY_TOP, 1.0])))
    }

    pub fn sticks(area: &Aabb, stuck: &Stuck) -> bool {
        let [x, _, z] = stuck.position;
        stuck.on_ground
            && (stuck.supported_here
                || x >= area.min[0] && x <= area.max[0] && z >= area.min[2] && z <= area.max[2])
    }

    fn shape_of(&self, level: &Level, state: BlockState) -> VoxelShape {
        collision_shape(state, level, self.pos, &CollisionContext::empty())
    }

    fn collision_related_state(&self) -> BlockState {
        let piston = &self.piston;
        if piston.extending || !piston.source || !is_piston(piston.moved) {
            return piston.moved;
        }
        let head = with_bool(
            PISTON_HEAD.default_state(),
            SHORT,
            piston.progress > SHORT_HEAD,
        );
        let head = with(head, TYPE, kind_of(is_sticky_piston(piston.moved)));
        with(
            head,
            FACING,
            facing(piston.moved).unwrap_or(Direction::Down).name(),
        )
    }

    fn moved_by_progress(&self, area: &Aabb) -> Aabb {
        let piston = &self.piston;
        let current = f64::from(if piston.extending {
            piston.progress - 1.0
        } else {
            1.0 - piston.progress
        });
        let step = piston.direction.offset();
        area.moved(
            [0, 1, 2].map(|axis| f64::from(self.pos[axis]) + current * f64::from(step[axis])),
        )
    }
}

fn movement_area(area: &Aabb, direction: Direction, amount: f64) -> Aabb {
    let delta = amount * f64::from(axis_step(direction));
    let (low, high) = (delta.min(0.0), delta.max(0.0));
    let axis = direction.axis();
    let edge = if axis_step(direction) > 0 {
        area.max[axis]
    } else {
        area.min[axis]
    };
    let mut min = area.min;
    let mut max = area.max;
    min[axis] = edge + low;
    max[axis] = edge + high;
    Aabb { min, max }
}

fn movement_into(outside: &Aabb, movement: Direction, area: &Aabb) -> f64 {
    let axis = movement.axis();
    if axis_step(movement) > 0 {
        outside.max[axis] - area.min[axis]
    } else {
        area.max[axis] - outside.min[axis]
    }
}

fn axis_step(direction: Direction) -> i32 {
    direction.offset()[direction.axis()]
}
