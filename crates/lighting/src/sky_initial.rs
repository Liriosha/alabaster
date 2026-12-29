use crate::chunk::LightChunkGetter;
use crate::engine::LightEngine;
use crate::pos::{block_node, column_node, section_node};
use crate::queue::increase_sky_source;
use crate::sky::{SOURCE, chunk_sources, lowest_or_open};
use crate::sky_sources::ChunkSkyLightSources;
use crate::sky_storage::SkyLayer;

const COLUMNS: usize = 256;

#[derive(Clone, Copy, Default)]
struct Edges {
    lowest: i32,
    north: i32,
    south: i32,
    west: i32,
    east: i32,
    neighbor: i32,
}

struct ChunkEdges {
    columns: [Edges; COLUMNS],
    highest: i32,
}

impl ChunkEdges {
    fn new(around: [Option<&ChunkSkyLightSources>; 5]) -> ChunkEdges {
        let [sources, north, south, west, east] = around;
        let mut columns = [Edges::default(); COLUMNS];
        let mut highest = i32::MIN;
        for z in 0..16 {
            for x in 0..16 {
                let lowest = lowest_or_open(sources, x, z);
                let north = if z == 0 {
                    lowest_or_open(north, x, 15)
                } else {
                    lowest_or_open(sources, x, z - 1)
                };
                let south = if z == 15 {
                    lowest_or_open(south, x, 0)
                } else {
                    lowest_or_open(sources, x, z + 1)
                };
                let west = if x == 0 {
                    lowest_or_open(west, 15, z)
                } else {
                    lowest_or_open(sources, x - 1, z)
                };
                let east = if x == 15 {
                    lowest_or_open(east, 0, z)
                } else {
                    lowest_or_open(sources, x + 1, z)
                };
                let neighbor = north.max(south).max(west.max(east));
                columns[(z * 16 + x) as usize] = Edges {
                    lowest,
                    north,
                    south,
                    west,
                    east,
                    neighbor,
                };
                highest = highest.max(lowest);
            }
        }
        ChunkEdges { columns, highest }
    }
}

impl LightEngine<SkyLayer> {
    pub(crate) fn propagate_sky_sources<G: LightChunkGetter>(
        &mut self,
        getter: &G,
        chunk_x: i32,
        chunk_z: i32,
    ) {
        let column = column_node(chunk_x, chunk_z);
        self.storage.set_light_enabled(column, true);
        let edges = ChunkEdges::new([
            chunk_sources(getter, chunk_x, chunk_z),
            chunk_sources(getter, chunk_x, chunk_z - 1),
            chunk_sources(getter, chunk_x, chunk_z + 1),
            chunk_sources(getter, chunk_x - 1, chunk_z),
            chunk_sources(getter, chunk_x + 1, chunk_z),
        ]);
        let top = self.storage.top_section_y(column);
        let bottom = self.storage.bottom_section_y();
        for section_y in (bottom..top).rev() {
            let Some(layer) = self
                .storage
                .layer_mut(section_node(chunk_x, section_y, chunk_z))
            else {
                continue;
            };
            let min_y = section_y << 4;
            let max_y = min_y + 15;
            let open = edges.highest <= min_y;
            if open {
                layer.set_all(SOURCE);
            }
            let mut sources_below = false;
            for (index, edge) in edges.columns.iter().enumerate() {
                if edge.lowest > max_y {
                    continue;
                }
                let (x, z) = (index as i32 & 15, index as i32 >> 4);
                let from = min_y.max(edge.lowest);
                if !open {
                    layer.set_column(x, z, from & 15, 15, SOURCE);
                }
                let upper = max_y.min(edge.neighbor.saturating_sub(1));
                let highest = if upper < from && edge.lowest == from {
                    from
                } else {
                    upper
                };
                for y in (from..=highest).rev() {
                    let entry = increase_sky_source(
                        y == edge.lowest,
                        y < edge.north,
                        y < edge.south,
                        y < edge.west,
                        y < edge.east,
                    );
                    self.increases
                        .push(block_node(chunk_x << 4 | x, y, chunk_z << 4 | z), entry);
                }
                if edge.lowest < min_y {
                    sources_below = true;
                }
            }
            if !sources_below {
                break;
            }
        }
    }
}
