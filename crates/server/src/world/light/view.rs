use calcite_data::BlockState;
use calcite_lighting::{ChunkBlocks, ChunkSkyLightSources, LightChunkGetter};
use calcite_world::{Chunk, Palette, Section};

use crate::world::Slot;
use crate::world::proto::Proto;

#[derive(Clone, Copy)]
pub(super) struct ChunkView<'a> {
    min_y: i32,
    sections: &'a [Section],
}

impl<'a> ChunkView<'a> {
    pub(super) fn of(chunk: &'a Chunk) -> ChunkView<'a> {
        ChunkView {
            min_y: chunk.min_y,
            sections: &chunk.sections,
        }
    }
}

impl ChunkBlocks for ChunkView<'_> {
    fn min_section_y(&self) -> i32 {
        self.min_y >> 4
    }

    fn section_count(&self) -> usize {
        self.sections.len()
    }

    fn has_only_air(&self, section: usize) -> bool {
        self.sections[section].has_only_air()
    }

    fn block_state(&self, local_x: i32, y: i32, local_z: i32) -> BlockState {
        let index = usize::try_from((y - self.min_y) >> 4).ok();
        match index.and_then(|index| self.sections.get(index)) {
            None => BlockState::AIR,
            Some(section) => state(
                section
                    .blocks
                    .get(((((y & 15) << 4 | local_z) << 4) | local_x) as usize),
            ),
        }
    }

    fn may_emit_light(&self, section: usize) -> bool {
        match &self.sections[section].blocks.palette {
            Palette::Single(id) => emits_light(*id),
            Palette::Indirect(entries) => entries.iter().any(|&id| emits_light(id)),
            Palette::Global => true,
        }
    }

    fn for_each_in_section(&self, section: usize, mut visit: impl FnMut(usize, BlockState)) {
        let blocks = &self.sections[section].blocks;
        for index in 0..4096 {
            visit(index, state(blocks.get(index)));
        }
    }
}

fn state(id: u32) -> BlockState {
    u16::try_from(id)
        .ok()
        .and_then(BlockState::from_id)
        .unwrap_or(BlockState::AIR)
}

fn emits_light(id: u32) -> bool {
    state(id).light().emission() != 0
}

pub(super) struct LevelChunks<'a> {
    pub(super) slots: &'a crate::world::pos_hash::PosMap<(i32, i32), Slot>,
    pub(super) protos: &'a crate::world::pos_hash::PosMap<(i32, i32), Proto>,
    pub(super) sources: &'a crate::world::pos_hash::PosMap<(i32, i32), ChunkSkyLightSources>,
    pub(super) lent: &'a crate::world::pos_hash::PosMap<(i32, i32), Vec<Section>>,
    pub(super) min_y: i32,
}

impl LightChunkGetter for LevelChunks<'_> {
    type Blocks<'b>
        = ChunkView<'b>
    where
        Self: 'b;

    fn blocks(&self, x: i32, z: i32) -> Option<ChunkView<'_>> {
        match (self.slots.get(&(x, z)), self.protos.get(&(x, z))) {
            (Some(Slot::Loaded { chunk, .. }), _) => Some(ChunkView::of(chunk)),
            (None, Some(proto)) => Some(ChunkView::of(&proto.chunk)),
            (None, None) => self.lent.get(&(x, z)).map(|sections| ChunkView {
                min_y: self.min_y,
                sections,
            }),
        }
    }

    fn sky_sources(&self, x: i32, z: i32) -> Option<&ChunkSkyLightSources> {
        self.sources.get(&(x, z))
    }
}
