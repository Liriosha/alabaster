use std::sync::LazyLock;

use calcite_data::{Block, BlockState, Direction};

use super::super::Level;
use super::super::blocks::{Pos, UPDATE_ALL, named};
use super::super::game_events::{Context, Source};
use super::super::interaction::{facing, value, with_bool};
use super::{Opening, center};
use crate::physics::Aabb;

pub(in crate::world) static TRAPPED_CHEST: LazyLock<Block> =
    LazyLock::new(|| named("minecraft:trapped_chest"));

const RECHECK_DELAY: i32 = 5;
const MAX_SIGNAL: i32 = 15;
const SEARCH_BUFFER: f64 = 4.0;
const OPEN_COUNT_EVENT: i32 = 1;
const OPEN: &str = "open";
const CHEST_TYPE: &str = "type";
pub(super) const CONTAINER_OPEN: &str = "minecraft:container_open";
pub(super) const CONTAINER_CLOSE: &str = "minecraft:container_close";

#[derive(Default)]
pub struct Openers {
    count: i32,
    max_range: f64,
}

fn chest_sound_position(state: BlockState, pos: Pos) -> Option<[f64; 3]> {
    let kind = value(state, CHEST_TYPE)?;
    if kind == "left" {
        return None;
    }
    let mut position = center(pos);
    if kind == "right" {
        let direction = facing(state)?.counter_clockwise();
        let [x, _, z] = direction.offset();
        position[0] += f64::from(x) * 0.5;
        position[2] += f64::from(z) * 0.5;
    }
    Some(position)
}

fn barrel_sound_position(state: BlockState, pos: Pos) -> [f64; 3] {
    let [x, y, z] = facing(state).unwrap_or(Direction::Up).offset();
    let mut position = center(pos);
    position[0] += f64::from(x) / 2.0;
    position[1] += f64::from(y) / 2.0;
    position[2] += f64::from(z) / 2.0;
    position
}

impl Level {
    pub fn start_open(&mut self, pos: Pos, range: f64, source: Source) {
        match self.opening(pos) {
            Some(Opening::Chest | Opening::Barrel | Opening::EnderChest) => {
                let counter = self.containers.openers.entry(pos).or_default();
                let previous = counter.count;
                counter.count += 1;
                let current = counter.count;
                if previous == 0 {
                    self.on_open_changed(pos, true);
                    self.block_game_event(CONTAINER_OPEN, pos, Context::of(Some(source), None));
                    let block = self.block(pos).block();
                    self.schedule_tick(pos, block, RECHECK_DELAY);
                }
                self.opener_count_changed(pos, previous, current);
                let counter = self.containers.openers.entry(pos).or_default();
                counter.max_range = counter.max_range.max(range);
            }
            Some(Opening::ShulkerBox) => self.shulker_start_open(pos, source),
            _ => {}
        }
    }

    pub fn stop_open(&mut self, pos: Pos, source: Source) {
        match self.opening(pos) {
            Some(Opening::Chest | Opening::Barrel | Opening::EnderChest) => {
                let counter = self.containers.openers.entry(pos).or_default();
                let previous = counter.count;
                counter.count -= 1;
                let current = counter.count;
                if current == 0 {
                    counter.max_range = 0.0;
                    self.on_open_changed(pos, false);
                    self.block_game_event(CONTAINER_CLOSE, pos, Context::of(Some(source), None));
                }
                self.opener_count_changed(pos, previous, current);
            }
            Some(Opening::ShulkerBox) => self.shulker_stop_open(pos, source),
            _ => {}
        }
    }

    pub(in crate::world) fn recheck_openers(&mut self, pos: Pos) {
        if !matches!(
            self.opening(pos),
            Some(Opening::Chest | Opening::Barrel | Opening::EnderChest)
        ) {
            return;
        }
        let users = self.container_user_ranges(pos);
        let count = users.len() as i32;
        let counter = self.containers.openers.entry(pos).or_default();
        counter.max_range = users.iter().fold(0.0, |max: f64, range| max.max(*range));
        let previous = counter.count;
        counter.count = count;
        if previous != count {
            if count != 0 && previous == 0 {
                self.on_open_changed(pos, true);
                self.block_game_event(CONTAINER_OPEN, pos, Context::default());
            } else if count == 0 {
                self.on_open_changed(pos, false);
                self.block_game_event(CONTAINER_CLOSE, pos, Context::default());
            }
        }
        self.opener_count_changed(pos, previous, count);
        if count > 0 {
            let block = self.block(pos).block();
            self.schedule_tick(pos, block, RECHECK_DELAY);
        }
    }

    pub fn container_user_search(&self, pos: Pos) -> Aabb {
        let range = self
            .containers
            .openers
            .get(&pos)
            .map_or(0.0, |counter| counter.max_range)
            + SEARCH_BUFFER;
        let [x, y, z] = pos.map(f64::from);
        Aabb::new([x, y, z], [x + 1.0, y + 1.0, z + 1.0]).inflate([range; 3])
    }

    fn container_user_ranges(&self, pos: Pos) -> Vec<f64> {
        let search = self.container_user_search(pos);
        self.containers
            .users
            .iter()
            .filter(|user| user.opened.contains(&pos) && user.bounds.intersects(&search))
            .map(|user| user.range)
            .collect()
    }

    pub(in crate::world) fn has_container_users(&self, pos: Pos) -> bool {
        !self.container_user_ranges(pos).is_empty()
    }

    fn on_open_changed(&mut self, pos: Pos, opened: bool) {
        let state = self.block(pos);
        let position = match self.opening(pos) {
            Some(Opening::Chest) => chest_sound_position(state, pos),
            Some(Opening::Barrel) => Some(barrel_sound_position(state, pos)),
            _ => Some(center(pos)),
        };
        if let Some(position) = position {
            self.container_sound(pos, position, opened);
        }
        if self.opening(pos) == Some(Opening::Barrel) {
            self.set_block(pos, with_bool(state, OPEN, opened), UPDATE_ALL);
        }
    }

    fn opener_count_changed(&mut self, pos: Pos, previous: i32, current: i32) {
        if matches!(
            self.opening(pos),
            Some(Opening::Chest | Opening::EnderChest)
        ) {
            let block = self.block(pos).block();
            self.block_event(pos, block, OPEN_COUNT_EVENT as u8, current as u8);
            if block == *TRAPPED_CHEST && previous != current {
                let front = facing(self.block(pos)).map(Direction::opposite);
                let orientation = self.initial_orientation(front, Some(Direction::Up));
                self.update_neighbors_oriented(pos, block, orientation);
                self.update_neighbors_oriented(Direction::Down.relative(pos), block, orientation);
            }
        }
    }

    pub(in crate::world) fn trapped_chest_signal(&self, pos: Pos) -> i32 {
        self.containers
            .openers
            .get(&pos)
            .map_or(0, |counter| counter.count.clamp(0, MAX_SIGNAL))
    }

    pub fn open_count(&self, pos: Pos) -> i32 {
        self.containers
            .openers
            .get(&pos)
            .map_or(0, |counter| counter.count)
    }
}
