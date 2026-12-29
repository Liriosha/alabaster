use calcite_data::{Block, BlockState, poi_types};
use calcite_world::Occupancy;

use super::super::Game;
use super::bounds::{BlockBox, TestBox};
use crate::world::Level;
use crate::world::block_entities::{Data, TestInstance};
use crate::world::blocks::{Pos, UPDATE_ALL};

const TEST_INSTANCE_POI: &str = "minecraft:test_instance";
const CLEAR_FLAGS: u32 = 818;

fn block(name: &str) -> Block {
    Block::from_name(name).unwrap_or_else(|| panic!("{name} is a block"))
}

pub fn test_instance_at(level: &Level, pos: Pos) -> Option<&TestInstance> {
    match &level.block_entity(pos)?.data {
        Data::TestInstance(test) => Some(test),
        _ => None,
    }
}

pub fn test_box_at(level: &Level, pos: Pos) -> Option<TestBox> {
    test_instance_at(level, pos).map(|test| TestBox::of(pos, test))
}

pub fn find_test_blocks(level: &Level, center: Pos, radius: i32) -> Vec<Pos> {
    let Some(kind) = poi_types()
        .iter()
        .position(|poi| poi.name == TEST_INSTANCE_POI)
    else {
        return Vec::new();
    };
    let is_test = |found: u16| usize::from(found) == kind;
    level
        .poi
        .borrow_mut()
        .in_range(&is_test, center, radius, Occupancy::Any)
        .into_iter()
        .map(|record| record.pos)
        .collect()
}

pub fn find_nearest_test(level: &Level, center: Pos, radius: i32) -> Option<Pos> {
    let distance = |pos: &Pos| {
        (0..3)
            .map(|axis| (pos[axis] - center[axis]).abs())
            .sum::<i32>()
    };
    let mut nearest: Option<Pos> = None;
    for pos in find_test_blocks(level, center, radius) {
        if nearest
            .as_ref()
            .is_none_or(|best| distance(&pos) < distance(best))
        {
            nearest = Some(pos);
        }
    }
    nearest
}

pub fn find_test_containing(level: &mut Level, pos: Pos, radius: i32) -> Option<Pos> {
    find_test_blocks(level, pos, radius)
        .into_iter()
        .find(|&found| {
            level.load_chunk_at(found);
            test_box_at(level, found).is_some_and(|test| test.structure_box().contains(pos))
        })
}

pub fn looked_at_test(
    level: &mut Level,
    center: Pos,
    eye: [f64; 3],
    look: [f64; 3],
) -> Option<Pos> {
    let end = std::array::from_fn(|axis| eye[axis] + look[axis] * 250.0);
    let mut hits: Vec<Pos> = find_test_blocks(level, center, 250)
        .into_iter()
        .filter(|&found| {
            level.load_chunk_at(found);
            test_box_at(level, found)
                .is_some_and(|test| test.structure_box().aabb().clip(eye, end).is_some())
        })
        .collect();
    let dist_sqr = |pos: &Pos| {
        (0..3)
            .map(|axis| f64::from(pos[axis] - center[axis]).powi(2))
            .sum::<f64>()
    };
    hits.sort_by(|left, right| dist_sqr(left).total_cmp(&dist_sqr(right)));
    hits.into_iter().next()
}

impl Game {
    pub(in crate::game) fn clear_space_for_structure(&mut self, level: usize, area: &BlockBox) {
        let (stone, air) = (block("minecraft:stone").default_state(), BlockState::AIR);
        let ground = area.min[1] - 1;
        let world_level = &mut self.shared.world.levels[level];
        for pos in area.positions() {
            let state = if pos[1] < ground { stone } else { air };
            world_level.set_block(pos, state, CLEAR_FLAGS);
            world_level.update_neighbors_at(pos, state.block());
        }
        world_level.clear_block_ticks_in(area.min, area.max);
        world_level.clear_block_events_in(area.min, area.max);
        for id in self.entities[level].search(&area.aabb()) {
            self.discard_entity(level, id);
        }
    }

    pub(in crate::game) fn remove_barriers(&mut self, level: usize, test: &TestBox) {
        let barrier = block("minecraft:barrier");
        let world_level = &mut self.shared.world.levels[level];
        for pos in test.boundary() {
            if world_level.block(pos).block() == barrier {
                world_level.set_block(pos, BlockState::AIR, UPDATE_ALL);
            }
        }
    }
}
