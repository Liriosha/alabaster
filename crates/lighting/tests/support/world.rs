use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};
use std::sync::OnceLock;

use calcite_data::{Block, BlockState};
use calcite_lighting::{
    ChunkBlocks, ChunkSkyLightSources, DataLayer, LAYER_BYTES, LevelLightEngine, LightChunkGetter,
    LightLayer, has_different_light_properties,
};

const SECTION_BLOCKS: usize = 4096;

pub struct Section {
    states: Box<[BlockState; SECTION_BLOCKS]>,
    non_air: u16,
    emitters: u16,
}

impl Section {
    fn new() -> Section {
        Section {
            states: Box::new([BlockState::AIR; SECTION_BLOCKS]),
            non_air: 0,
            emitters: 0,
        }
    }

    fn set(&mut self, x: i32, y: i32, z: i32, state: BlockState) -> BlockState {
        let slot = &mut self.states[((y & 15) << 8 | (z & 15) << 4 | (x & 15)) as usize];
        let old = std::mem::replace(slot, state);
        self.non_air = self.non_air - u16::from(!old.is_air()) + u16::from(!state.is_air());
        self.emitters = self.emitters - u16::from(old.light().emission() != 0)
            + u16::from(state.light().emission() != 0);
        old
    }
}

pub struct Blocks {
    min_section_y: i32,
    sections: Vec<Section>,
}

impl ChunkBlocks for Blocks {
    fn min_section_y(&self) -> i32 {
        self.min_section_y
    }

    fn section_count(&self) -> usize {
        self.sections.len()
    }

    fn has_only_air(&self, section: usize) -> bool {
        self.sections[section].non_air == 0
    }

    fn block_state(&self, local_x: i32, y: i32, local_z: i32) -> BlockState {
        let index = (y >> 4) - self.min_section_y;
        let Some(section) = usize::try_from(index)
            .ok()
            .and_then(|index| self.sections.get(index))
        else {
            return void_air();
        };
        if section.non_air == 0 {
            return BlockState::AIR;
        }
        section.states[((y & 15) << 8 | local_z << 4 | local_x) as usize]
    }

    fn may_emit_light(&self, section: usize) -> bool {
        self.sections[section].emitters != 0
    }

    fn for_each_in_section(&self, section: usize, mut visit: impl FnMut(usize, BlockState)) {
        for (index, &state) in self.sections[section].states.iter().enumerate() {
            visit(index, state);
        }
    }
}

pub struct TestChunk {
    pub blocks: Blocks,
    pub sources: ChunkSkyLightSources,
    pub lit: bool,
}

impl TestChunk {
    pub fn new(min_y: i32, height: i32) -> TestChunk {
        TestChunk {
            blocks: Blocks {
                min_section_y: min_y >> 4,
                sections: (0..height >> 4).map(|_| Section::new()).collect(),
            },
            sources: ChunkSkyLightSources::new(min_y),
            lit: false,
        }
    }

    pub fn copy_section(&mut self, index: usize, state: impl Fn(i32, i32, i32) -> BlockState) {
        let section = &mut self.blocks.sections[index];
        for y in 0..16 {
            for z in 0..16 {
                for x in 0..16 {
                    section.set(x, y, z, state(x, y, z));
                }
            }
        }
    }

    pub fn initialize_light_sources(&mut self) {
        self.sources.fill_from(&self.blocks);
    }
}

#[derive(Default)]
pub struct ChunkHasher(u64);

impl Hasher for ChunkHasher {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.0 = (self.0 ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
        }
    }

    fn write_i32(&mut self, value: i32) {
        self.0 =
            (self.0.rotate_left(32) ^ u64::from(value as u32)).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    }
}

pub type ChunkMap = HashMap<(i32, i32), TestChunk, BuildHasherDefault<ChunkHasher>>;

#[derive(Default)]
pub struct Chunks {
    pub loaded: ChunkMap,
    pub parked: ChunkMap,
    pub order: Vec<(i32, i32)>,
}

impl LightChunkGetter for Chunks {
    type Blocks<'a> = &'a Blocks;

    fn blocks(&self, x: i32, z: i32) -> Option<&Blocks> {
        self.loaded.get(&(x, z)).map(|chunk| &chunk.blocks)
    }

    fn sky_sources(&self, x: i32, z: i32) -> Option<&ChunkSkyLightSources> {
        self.loaded.get(&(x, z)).map(|chunk| &chunk.sources)
    }
}

pub struct Saved {
    pub y: i32,
    pub block: Option<[u8; LAYER_BYTES]>,
    pub sky: Option<[u8; LAYER_BYTES]>,
}

pub struct World {
    pub min_y: i32,
    pub height: i32,
    pub engine: LevelLightEngine,
    pub chunks: Chunks,
    pub saved: HashMap<(i32, i32), Vec<Saved>>,
}

impl World {
    pub fn new(min_y: i32, height: i32, sky: bool) -> World {
        World {
            min_y,
            height,
            engine: LevelLightEngine::new(min_y, height, sky),
            chunks: Chunks::default(),
            saved: HashMap::new(),
        }
    }

    pub fn put(&mut self, x: i32, z: i32, chunk: TestChunk) {
        self.chunks.parked.remove(&(x, z));
        self.chunks.loaded.insert((x, z), chunk);
        if !self.chunks.order.contains(&(x, z)) {
            self.chunks.order.push((x, z));
        }
    }

    pub fn chunk_mut(&mut self, x: i32, z: i32) -> &mut TestChunk {
        self.chunks
            .loaded
            .get_mut(&(x, z))
            .unwrap_or_else(|| panic!("chunk {x},{z} is not loaded"))
    }

    pub fn set(&mut self, x: i32, y: i32, z: i32, state: BlockState) {
        if y < self.min_y || y >= self.min_y + self.height {
            return;
        }
        let engine = &mut self.engine;
        let chunk = self
            .chunks
            .loaded
            .get_mut(&(x >> 4, z >> 4))
            .unwrap_or_else(|| panic!("no chunk holds {x},{z}"));
        let index = ((y >> 4) - chunk.blocks.min_section_y) as usize;
        let section = &mut chunk.blocks.sections[index];
        let was_empty = section.non_air == 0;
        if was_empty && state == BlockState::AIR {
            return;
        }
        let old = section.set(x, y, z, state);
        let is_empty = section.non_air == 0;
        if !chunk.lit {
            return;
        }
        if is_empty != was_empty {
            engine.update_section_status(x >> 4, y >> 4, z >> 4, is_empty);
        }
        if has_different_light_properties(old, state) {
            chunk.sources.update(&chunk.blocks, x & 15, y, z & 15);
            engine.check_block(x, y, z);
        }
    }

    pub fn unload(&mut self, x: i32, z: i32) {
        let mut saved = Vec::new();
        for y in self.engine.min_light_section()..self.engine.max_light_section() {
            let kept = |layer: LightLayer| {
                self.engine
                    .data_layer(layer, x, y, z)
                    .filter(|layer| !layer.is_empty())
                    .map(DataLayer::to_bytes)
            };
            let (block, sky) = (kept(LightLayer::Block), kept(LightLayer::Sky));
            if block.is_some() || sky.is_some() {
                saved.push(Saved { y, block, sky });
            }
        }
        self.saved.insert((x, z), saved);
        let chunk = self
            .chunks
            .loaded
            .remove(&(x, z))
            .unwrap_or_else(|| panic!("chunk {x},{z} is not loaded"));
        self.chunks.parked.insert((x, z), chunk);
        self.engine.update_chunk_status(&self.chunks, x, z);
    }

    pub fn load(&mut self, x: i32, z: i32) {
        let chunk = self
            .chunks
            .parked
            .remove(&(x, z))
            .unwrap_or_else(|| panic!("chunk {x},{z} is not unloaded"));
        self.chunks.loaded.insert((x, z), chunk);
        let mut any = false;
        for section in self.saved.remove(&(x, z)).unwrap_or_default() {
            let sky = section.sky.filter(|_| self.engine.has_sky_light());
            if section.block.is_none() && sky.is_none() {
                continue;
            }
            if !any {
                self.engine.retain_data(x, z, true);
                any = true;
            }
            if let Some(bytes) = section.block {
                self.engine.queue_section_data(
                    LightLayer::Block,
                    x,
                    section.y,
                    z,
                    Some(DataLayer::from_bytes(bytes)),
                );
            }
            if let Some(bytes) = sky {
                self.engine.queue_section_data(
                    LightLayer::Sky,
                    x,
                    section.y,
                    z,
                    Some(DataLayer::from_bytes(bytes)),
                );
            }
        }
    }
}

pub fn void_air() -> BlockState {
    static STATE: OnceLock<BlockState> = OnceLock::new();
    *STATE.get_or_init(|| {
        Block::from_name("minecraft:void_air")
            .expect("void air is a block")
            .default_state()
    })
}
