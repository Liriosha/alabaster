use calcite_data::Direction;

use super::super::Level;
use super::super::blocks::Pos;
use super::super::game_events::{Context, Source};
use super::super::interaction::facing;
use super::openers::{CONTAINER_CLOSE, CONTAINER_OPEN};
use super::{Opening, center};
use crate::physics::Aabb;

const OPEN_COUNT_EVENT: i32 = 1;
const PROGRESS_STEP: f32 = 0.1;
const UPDATE_FLAGS: u32 = 3;
const UPDATE_LIMIT: i32 = 512;
const LID_PEEK: f64 = 0.5;
const LID_MARGIN: f64 = 1.0e-6;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum Animation {
    #[default]
    Closed,
    Opening,
    Opened,
    Closing,
}

pub struct ShulkerPush {
    pub area: Aabb,
    pub direction: Direction,
}

#[derive(Default)]
pub struct ShulkerLid {
    count: i32,
    animation: Animation,
    progress: f32,
    progress_old: f32,
}

pub fn lid_box(pos: Pos, direction: Direction) -> Aabb {
    let mut min = [-0.5, 0.0, -0.5];
    let mut max = [0.5, 1.0, 0.5];
    for (axis, step) in direction.offset().into_iter().enumerate() {
        let step = f64::from(step);
        if step * LID_PEEK < 0.0 {
            min[axis] += step * LID_PEEK;
        } else if step * LID_PEEK > 0.0 {
            max[axis] += step * LID_PEEK;
        }
        let contraction = -step;
        if contraction < 0.0 {
            min[axis] -= contraction;
        } else if contraction > 0.0 {
            max[axis] -= contraction;
        }
    }
    let [x, y, z] = pos.map(f64::from);
    Aabb::new(min, max)
        .moved([x + 0.5, y, z + 0.5])
        .deflate(LID_MARGIN)
}

fn progress_delta_area(pos: Pos, direction: Direction, from: f32, to: f32) -> Aabb {
    let step = direction.offset().map(f64::from);
    let (highest, lowest) = (f64::from(from.max(to)), f64::from(from.min(to)));
    let [x, y, z] = pos.map(f64::from);
    Aabb::new([-0.5, 0.0, -0.5], [0.5, 1.0, 0.5])
        .expand_towards(step.map(|step| step * highest))
        .contract(step.map(|step| -step * (1.0 + lowest)))
        .moved([x + 0.5, y, z + 0.5])
}

impl Level {
    pub fn shulker_lid_box(&self, pos: Pos) -> Option<Aabb> {
        let closed = self
            .containers
            .shulkers
            .get(&pos)
            .is_none_or(|lid| lid.animation == Animation::Closed);
        if !closed {
            return None;
        }
        Some(lid_box(
            pos,
            facing(self.block(pos)).unwrap_or(Direction::Up),
        ))
    }

    pub fn shulker_collision(&self, pos: Pos) -> Option<calcite_physics::BlockEntityShape> {
        let lid = self.containers.shulkers.get(&pos)?;
        Some(calcite_physics::BlockEntityShape::ShulkerBox {
            progress_old: lid.progress_old,
            progress: lid.progress,
            closed: lid.animation == Animation::Closed,
        })
    }

    pub(super) fn shulker_start_open(&mut self, pos: Pos, source: Source) {
        let lid = self.containers.shulkers.entry(pos).or_default();
        lid.count = lid.count.max(0) + 1;
        let count = lid.count;
        let block = self.block(pos).block();
        self.block_event(pos, block, OPEN_COUNT_EVENT as u8, count as u8);
        if count == 1 {
            self.block_game_event(CONTAINER_OPEN, pos, Context::of(Some(source), None));
            self.container_sound(pos, center(pos), true);
        }
    }

    pub(super) fn shulker_stop_open(&mut self, pos: Pos, source: Source) {
        let lid = self.containers.shulkers.entry(pos).or_default();
        lid.count -= 1;
        let count = lid.count;
        let block = self.block(pos).block();
        self.block_event(pos, block, OPEN_COUNT_EVENT as u8, count as u8);
        if count <= 0 {
            self.block_game_event(CONTAINER_CLOSE, pos, Context::of(Some(source), None));
            self.container_sound(pos, center(pos), false);
        }
    }

    pub(super) fn shulker_event(&mut self, pos: Pos, kind: i32, data: i32) -> bool {
        if kind != OPEN_COUNT_EVENT {
            return false;
        }
        let lid = self.containers.shulkers.entry(pos).or_default();
        lid.count = data;
        if data == 0 {
            lid.animation = Animation::Closing;
        }
        if data == 1 {
            lid.animation = Animation::Opening;
        }
        true
    }

    pub(in crate::world) fn tick_shulker_box(&mut self, pos: Pos) -> Option<ShulkerPush> {
        if self.opening(pos) != Some(Opening::ShulkerBox) {
            self.containers.shulkers.remove(&pos);
            return None;
        }
        let opening = self
            .containers
            .shulkers
            .get(&pos)
            .is_some_and(|lid| lid.animation == Animation::Opening);
        if self.animate_shulker(pos) {
            let state = self.block(pos);
            self.update_neighbour_shapes(state, pos, UPDATE_FLAGS, UPDATE_LIMIT);
            self.update_neighbors_at(pos, state.block());
        }
        let lid = self.containers.shulkers.get(&pos)?;
        let direction = facing(self.block(pos))?;
        opening.then(|| ShulkerPush {
            area: progress_delta_area(pos, direction, lid.progress_old, lid.progress),
            direction,
        })
    }

    fn animate_shulker(&mut self, pos: Pos) -> bool {
        let Some(lid) = self.containers.shulkers.get_mut(&pos) else {
            return false;
        };
        lid.progress_old = lid.progress;
        let mut updates = false;
        match lid.animation {
            Animation::Closed => lid.progress = 0.0,
            Animation::Opening => {
                lid.progress += PROGRESS_STEP;
                updates |= lid.progress_old == 0.0;
                if lid.progress >= 1.0 {
                    lid.animation = Animation::Opened;
                    lid.progress = 1.0;
                    updates = true;
                }
            }
            Animation::Opened => lid.progress = 1.0,
            Animation::Closing => {
                lid.progress -= PROGRESS_STEP;
                updates |= lid.progress_old == 1.0;
                if lid.progress <= 0.0 {
                    lid.animation = Animation::Closed;
                    lid.progress = 0.0;
                    updates = true;
                }
            }
        }
        updates
    }
}
