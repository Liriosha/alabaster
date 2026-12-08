use calcite_data::BlockState;

use crate::chunk::ChunkBlocks;
use crate::occlusion::is_edge_occluded;

pub const NEGATIVE_INFINITY: i32 = i32::MIN;
const COLUMNS: usize = 256;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChunkSkyLightSources {
    min_y: i32,
    lowest: Box<[i32; COLUMNS]>,
}

impl ChunkSkyLightSources {
    pub fn new(level_min_y: i32) -> ChunkSkyLightSources {
        let min_y = level_min_y - 1;
        ChunkSkyLightSources {
            min_y,
            lowest: Box::new([min_y; COLUMNS]),
        }
    }

    pub fn fill_from(&mut self, blocks: &impl ChunkBlocks) {
        let Some(top) = (0..blocks.section_count())
            .rev()
            .find(|&section| !blocks.has_only_air(section))
        else {
            self.lowest.fill(self.min_y);
            return;
        };
        for z in 0..16 {
            for x in 0..16 {
                let edge = self.find_lowest_source_y(blocks, top, x, z).max(self.min_y);
                self.lowest[index(x, z)] = edge;
            }
        }
    }

    fn find_lowest_source_y(&self, blocks: &impl ChunkBlocks, top: usize, x: i32, z: i32) -> i32 {
        let mut top_y = (blocks.min_section_y() + top as i32 + 1) << 4;
        let mut top_state = BlockState::AIR;
        for section in (0..=top).rev() {
            let base_y = (blocks.min_section_y() + section as i32) << 4;
            if blocks.has_only_air(section) {
                top_state = BlockState::AIR;
                top_y = base_y;
                continue;
            }
            for y in (base_y..base_y + 16).rev() {
                let bottom_state = blocks.block_state(x, y, z);
                if is_edge_occluded(top_state, bottom_state) {
                    return top_y;
                }
                top_state = bottom_state;
                top_y -= 1;
            }
        }
        self.min_y
    }

    pub fn update(&mut self, blocks: &impl ChunkBlocks, x: i32, y: i32, z: i32) -> bool {
        let index = index(x, z);
        let current = self.lowest[index];
        if y + 1 < current {
            return false;
        }
        let middle = blocks.block_state(x, y, z);
        let updated = self
            .edge_update(
                blocks,
                [x, z],
                current,
                y + 1,
                [blocks.block_state(x, y + 1, z), middle],
            )
            .or_else(|| {
                self.edge_update(
                    blocks,
                    [x, z],
                    current,
                    y,
                    [middle, blocks.block_state(x, y - 1, z)],
                )
            });
        let Some(edge) = updated else {
            return false;
        };
        self.lowest[index] = edge;
        true
    }

    fn edge_update(
        &self,
        blocks: &impl ChunkBlocks,
        [x, z]: [i32; 2],
        old_edge: i32,
        edge: i32,
        [top, bottom]: [BlockState; 2],
    ) -> Option<i32> {
        if is_edge_occluded(top, bottom) {
            (edge > old_edge).then_some(edge)
        } else if edge == old_edge {
            Some(self.find_lowest_source_below(blocks, x, edge - 1, z, bottom))
        } else {
            None
        }
    }

    fn find_lowest_source_below(
        &self,
        blocks: &impl ChunkBlocks,
        x: i32,
        start_y: i32,
        z: i32,
        start: BlockState,
    ) -> i32 {
        let mut top_state = start;
        let mut top_y = start_y;
        while top_y > self.min_y {
            let bottom_state = blocks.block_state(x, top_y - 1, z);
            if is_edge_occluded(top_state, bottom_state) {
                return top_y;
            }
            top_state = bottom_state;
            top_y -= 1;
        }
        self.min_y
    }

    pub fn lowest_source_y(&self, x: i32, z: i32) -> i32 {
        self.extend_below_world(self.lowest[index(x, z)])
    }

    pub fn highest_lowest_source_y(&self) -> i32 {
        let highest = self
            .lowest
            .iter()
            .copied()
            .max()
            .expect("a chunk has columns");
        self.extend_below_world(highest)
    }

    fn extend_below_world(&self, value: i32) -> i32 {
        if value == self.min_y {
            NEGATIVE_INFINITY
        } else {
            value
        }
    }
}

fn index(x: i32, z: i32) -> usize {
    (x + z * 16) as usize
}
