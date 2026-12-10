use calcite_data::{Block, BlockState};

use crate::pos::Node;
use crate::sky_sources::ChunkSkyLightSources;

pub trait ChunkBlocks {
    fn min_section_y(&self) -> i32;

    fn section_count(&self) -> usize;

    fn has_only_air(&self, section: usize) -> bool;

    fn block_state(&self, local_x: i32, y: i32, local_z: i32) -> BlockState;

    fn may_emit_light(&self, _section: usize) -> bool {
        true
    }

    fn for_each_in_section(&self, section: usize, mut visit: impl FnMut(usize, BlockState)) {
        let base_y = (self.min_section_y() + section as i32) << 4;
        for index in 0..4096 {
            let (x, y, z) = (index as i32 & 15, index as i32 >> 8, index as i32 >> 4 & 15);
            visit(index, self.block_state(x, base_y + y, z));
        }
    }
}

pub trait LightChunkGetter {
    type Blocks<'a>: ChunkBlocks
    where
        Self: 'a;

    fn blocks(&self, x: i32, z: i32) -> Option<Self::Blocks<'_>>;

    fn sky_sources(&self, x: i32, z: i32) -> Option<&ChunkSkyLightSources>;
}

impl<T: ChunkBlocks + ?Sized> ChunkBlocks for &T {
    fn min_section_y(&self) -> i32 {
        (**self).min_section_y()
    }

    fn section_count(&self) -> usize {
        (**self).section_count()
    }

    fn has_only_air(&self, section: usize) -> bool {
        (**self).has_only_air(section)
    }

    fn block_state(&self, local_x: i32, y: i32, local_z: i32) -> BlockState {
        (**self).block_state(local_x, y, local_z)
    }

    fn may_emit_light(&self, section: usize) -> bool {
        (**self).may_emit_light(section)
    }

    fn for_each_in_section(&self, section: usize, visit: impl FnMut(usize, BlockState)) {
        (**self).for_each_in_section(section, visit);
    }
}

pub fn for_each_light_source(
    blocks: &impl ChunkBlocks,
    chunk_x: i32,
    chunk_z: i32,
    mut found: impl FnMut(i32, i32, i32, BlockState),
) {
    for section in 0..blocks.section_count() {
        if blocks.has_only_air(section) || !blocks.may_emit_light(section) {
            continue;
        }
        let base_y = (blocks.min_section_y() + section as i32) << 4;
        blocks.for_each_in_section(section, |index, state| {
            if state.light().emission() != 0 {
                let (x, y, z) = (index as i32 & 15, index as i32 >> 8, index as i32 >> 4 & 15);
                found(chunk_x << 4 | x, base_y + y, chunk_z << 4 | z, state);
            }
        });
    }
}

const CACHED_CHUNKS: usize = 64;

type CachedChunk<B> = Option<((i32, i32), Option<B>)>;

pub(crate) struct ChunkCache<'a, G: LightChunkGetter + 'a> {
    getter: &'a G,
    entries: [CachedChunk<G::Blocks<'a>>; CACHED_CHUNKS],
    bedrock: BlockState,
}

impl<'a, G: LightChunkGetter> ChunkCache<'a, G> {
    pub(crate) fn new(getter: &'a G) -> Self {
        ChunkCache {
            getter,
            entries: [const { None }; CACHED_CHUNKS],
            bedrock: Block::from_name("minecraft:bedrock")
                .expect("bedrock is a block")
                .default_state(),
        }
    }

    pub(crate) fn getter(&self) -> &'a G {
        self.getter
    }

    fn chunk(&mut self, x: i32, z: i32) -> Option<&G::Blocks<'a>> {
        let entry = &mut self.entries[((x & 7) << 3 | z & 7) as usize];
        if !matches!(entry, Some((position, _)) if *position == (x, z)) {
            *entry = Some(((x, z), self.getter.blocks(x, z)));
        }
        entry.as_ref().and_then(|(_, chunk)| chunk.as_ref())
    }

    pub(crate) fn state(&mut self, node: Node) -> BlockState {
        match self.chunk(node.x >> 4, node.z >> 4) {
            Some(chunk) => chunk.block_state(node.x & 15, node.y, node.z & 15),
            None => self.bedrock,
        }
    }
}
