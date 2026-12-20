use crate::chunk::{ChunkBlocks, LightChunkGetter};
use crate::level::{LevelLightEngine, LightLayer};

impl LevelLightEngine {
    pub fn initialize_light_sections(
        &mut self,
        chunk_x: i32,
        chunk_z: i32,
        blocks: &impl ChunkBlocks,
    ) {
        for section in 0..blocks.section_count() {
            if !blocks.has_only_air(section) {
                let section_y = self.min_section_y() + section as i32;
                self.update_section_status(chunk_x, section_y, chunk_z, false);
            }
        }
    }

    pub fn finish_initialize_light<G: LightChunkGetter>(
        &mut self,
        chunks: &G,
        chunk_x: i32,
        chunk_z: i32,
        lighted: bool,
    ) {
        self.set_light_enabled(chunks, chunk_x, chunk_z, lighted);
        self.retain_data(chunk_x, chunk_z, false);
    }

    pub fn light_chunk<G: LightChunkGetter>(
        &mut self,
        chunks: &G,
        chunk_x: i32,
        chunk_z: i32,
        lighted: bool,
    ) {
        if !lighted {
            self.propagate_light_sources(chunks, chunk_x, chunk_z);
        }
    }

    pub fn update_chunk_status<G: LightChunkGetter>(
        &mut self,
        chunks: &G,
        chunk_x: i32,
        chunk_z: i32,
    ) {
        self.retain_data(chunk_x, chunk_z, false);
        self.set_light_enabled(chunks, chunk_x, chunk_z, false);
        for section_y in self.min_light_section()..self.max_light_section() {
            self.queue_section_data(LightLayer::Block, chunk_x, section_y, chunk_z, None);
            self.queue_section_data(LightLayer::Sky, chunk_x, section_y, chunk_z, None);
        }
        for section_y in self.min_section_y()..self.min_section_y() + self.section_count() {
            self.update_section_status(chunk_x, section_y, chunk_z, true);
        }
    }
}
