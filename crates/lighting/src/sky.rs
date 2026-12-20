use crate::chunk::{ChunkCache, LightChunkGetter};
use crate::engine::LightEngine;
use crate::pos::{
    Direction, block_node, block_to_section, column_node, nibble_index, node_x, node_y, node_z,
    section_node,
};
use crate::queue::{
    PULL_LIGHT_IN, decrease_all_directions, decrease_skip_one_direction,
    increase_skip_one_direction,
};
use crate::sky_sources::{ChunkSkyLightSources, NEGATIVE_INFINITY};
use crate::sky_storage::SkyLayer;

pub(crate) const SOURCE: u8 = 15;
const REMOVE_TOP_SKY_SOURCE: u16 = decrease_all_directions(SOURCE);
const REMOVE_SKY_SOURCE: u16 = decrease_skip_one_direction(SOURCE, Direction::Up);
pub(crate) const ADD_SKY_SOURCE: u16 = increase_skip_one_direction(SOURCE, false, Direction::Up);

pub(crate) fn chunk_sources<G: LightChunkGetter>(
    getter: &G,
    chunk_x: i32,
    chunk_z: i32,
) -> Option<&ChunkSkyLightSources> {
    getter.sky_sources(chunk_x, chunk_z)
}

fn lowest_source_y<G: LightChunkGetter>(getter: &G, x: i32, z: i32, default: i32) -> i32 {
    chunk_sources(getter, x >> 4, z >> 4)
        .map_or(default, |sources| sources.lowest_source_y(x & 15, z & 15))
}

pub(crate) fn lowest_or_open(sources: Option<&ChunkSkyLightSources>, x: i32, z: i32) -> i32 {
    sources.map_or(NEGATIVE_INFINITY, |sources| sources.lowest_source_y(x, z))
}

impl LightEngine<SkyLayer> {
    pub(crate) fn check_sky_node<G: LightChunkGetter>(
        &mut self,
        chunks: &mut ChunkCache<G>,
        node: i64,
    ) {
        let (x, y, z) = (node_x(node), node_y(node), node_z(node));
        let section = block_to_section(node);
        let lowest = if self.storage.light_on_in_section(section) {
            lowest_source_y(chunks.getter(), x, z, i32::MAX)
        } else {
            i32::MAX
        };
        if lowest != i32::MAX {
            let bottom = self.storage.bottom_section_y().wrapping_shl(4);
            self.remove_sources_below(x, z, lowest, bottom);
            self.add_sources_above(chunks.getter(), x, z, lowest, bottom);
        }
        let Some(slot) = self.storage.slot(section) else {
            return;
        };
        if y >= lowest {
            self.enqueue_decrease(node, REMOVE_SKY_SOURCE);
            self.enqueue_increase(node, ADD_SKY_SOURCE);
            return;
        }
        let index = nibble_index(node);
        let old_level = self.storage.level(slot, index);
        if old_level > 0 {
            self.storage.set_level(slot, index, 0);
            self.enqueue_decrease(node, decrease_all_directions(old_level));
        } else {
            self.enqueue_decrease(node, PULL_LIGHT_IN);
        }
    }

    fn remove_sources_below(&mut self, x: i32, z: i32, lowest: i32, world_bottom: i32) {
        if lowest <= world_bottom {
            return;
        }
        let start_y = lowest - 1;
        let mut section_y = start_y >> 4;
        while self.storage.has_light_data_at_or_below(section_y) {
            if self
                .storage
                .storing(section_node(x >> 4, section_y, z >> 4))
            {
                let bottom = section_y << 4;
                for y in (bottom..=(bottom + 15).min(start_y)).rev() {
                    let node = block_node(x, y, z);
                    if self.storage.stored_level(node) != SOURCE {
                        return;
                    }
                    self.storage.set_stored_level(node, 0);
                    let entry = if y == lowest - 1 {
                        REMOVE_TOP_SKY_SOURCE
                    } else {
                        REMOVE_SKY_SOURCE
                    };
                    self.enqueue_decrease(node, entry);
                }
            }
            section_y -= 1;
        }
    }

    fn add_sources_above<G: LightChunkGetter>(
        &mut self,
        getter: &G,
        x: i32,
        z: i32,
        lowest: i32,
        world_bottom: i32,
    ) {
        let neighbor = lowest_source_y(getter, x - 1, z, i32::MIN)
            .max(lowest_source_y(getter, x + 1, z, i32::MIN))
            .max(
                lowest_source_y(getter, x, z - 1, i32::MIN).max(lowest_source_y(
                    getter,
                    x,
                    z + 1,
                    i32::MIN,
                )),
            );
        let start_y = lowest.max(world_bottom);
        let mut section_y = start_y >> 4;
        while !self
            .storage
            .is_above_data(section_node(x >> 4, section_y, z >> 4))
        {
            if self
                .storage
                .storing(section_node(x >> 4, section_y, z >> 4))
            {
                let bottom = section_y << 4;
                for y in bottom.max(start_y)..=bottom + 15 {
                    let node = block_node(x, y, z);
                    if self.storage.stored_level(node) == SOURCE {
                        return;
                    }
                    self.storage.set_stored_level(node, SOURCE);
                    if y < neighbor || y == lowest {
                        self.enqueue_increase(node, ADD_SKY_SOURCE);
                    }
                }
            }
            section_y += 1;
        }
    }

    pub(crate) fn set_sky_light_enabled<G: LightChunkGetter>(
        &mut self,
        getter: &G,
        chunk_x: i32,
        chunk_z: i32,
        enable: bool,
    ) {
        let column = column_node(chunk_x, chunk_z);
        self.storage.set_light_enabled(column, enable);
        if !enable {
            return;
        }
        let highest = chunk_sources(getter, chunk_x, chunk_z)
            .map_or(NEGATIVE_INFINITY, |sources| {
                sources.highest_lowest_source_y()
            });
        let lowest_fully_source = (highest.wrapping_sub(1) >> 4) + 1;
        let top = self.storage.top_section_y(column);
        let bottom = self.storage.bottom_section_y().max(lowest_fully_source);
        for section_y in (bottom..top).rev() {
            if let Some(layer) = self
                .storage
                .layer_mut(section_node(chunk_x, section_y, chunk_z))
                && layer.is_empty()
            {
                layer.fill(SOURCE);
            }
        }
    }
}
