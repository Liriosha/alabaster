use calcite_lighting::{DataLayer, LightChunkGetter, LightLayer};

use super::generated::forget;
use super::view::LevelChunks;
use super::{LevelLight, Status};
use crate::world::Slot;
use crate::world::chunk_map::ChunkMap;
use crate::world::proto::Proto;

pub const BATCH: usize = 1000;

pub enum Task {
    CheckBlock([i32; 3]),
    SectionStatus([i32; 3], bool),
    QueueData(LightLayer, [i32; 3], DataLayer),
    RetainData((i32, i32), bool),
    InitializeLight((i32, i32)),
    FinishInitialize((i32, i32), bool),
    LightChunk((i32, i32), bool),
    FinishLightChunk((i32, i32)),
    Forget((i32, i32)),
}

impl LevelLight {
    pub(super) fn run_batch(
        &mut self,
        slots: &crate::world::pos_hash::PosMap<(i32, i32), Slot>,
        protos: &crate::world::pos_hash::PosMap<(i32, i32), Proto>,
        chunk_map: &ChunkMap,
    ) {
        self.version += 1;
        let count = self.tasks.len().min(BATCH);
        let batch: Vec<Task> = self.tasks.drain(..count).collect();
        let getter = LevelChunks {
            slots,
            protos,
            sources: &self.sources,
            lent: &self.lent,
            min_y: self.min_y,
        };
        let mut post_updates = Vec::new();
        for task in batch {
            match task {
                Task::CheckBlock([x, y, z]) => self.engine.check_block(x, y, z),
                Task::SectionStatus([x, y, z], empty) => {
                    self.engine.update_section_status(x, y, z, empty);
                    for dx in -1..=1 {
                        for dz in -1..=1 {
                            self.dirty.sections((x + dx, z + dz), y - 1..=y + 1);
                        }
                    }
                }
                Task::QueueData(layer, [x, y, z], data) => {
                    self.engine.queue_section_data(layer, x, y, z, Some(data));
                    self.dirty.sections((x, z), y..=y);
                }
                Task::RetainData((x, z), retain) => self.engine.retain_data(x, z, retain),
                Task::InitializeLight((x, z)) => {
                    if let Some(blocks) = getter.blocks(x, z) {
                        self.engine.initialize_light_sections(x, z, &blocks);
                    }
                    for dx in -1..=1 {
                        for dz in -1..=1 {
                            self.dirty.column((x + dx, z + dz));
                        }
                    }
                }
                Task::LightChunk((x, z), lighted) => {
                    self.engine.light_chunk(&getter, x, z, lighted);
                    self.dirty.column((x, z));
                }
                Task::Forget((x, z)) => forget(&mut self.engine, &getter, x, z),
                Task::FinishInitialize(..) | Task::FinishLightChunk(_) => post_updates.push(task),
            }
        }
        self.engine.run_light_updates(&getter);
        let (min_section, max_section) = (
            self.engine.min_light_section(),
            self.engine.max_light_section(),
        );
        for layer in [LightLayer::Block, LightLayer::Sky] {
            for [x, y, z] in self.engine.take_light_updates(layer) {
                self.dirty.sections((x, z), y..=y);
                if !matches!(
                    self.status.get(&(x, z)),
                    None | Some(Status::Initializing(_))
                ) {
                    self.touched.push((x, z));
                }
                if (min_section..=max_section).contains(&y)
                    && self.is_ticking(slots, chunk_map, (x, z))
                {
                    self.changes
                        .section_changed(layer, (x, z), (y - min_section) as usize);
                }
            }
        }
        for task in post_updates {
            match task {
                Task::FinishInitialize((x, z), lighted) => {
                    self.engine.finish_initialize_light(&getter, x, z, lighted);
                    if !self.status.contains_key(&(x, z)) {
                        continue;
                    }
                    self.status.insert((x, z), Status::Initialized(lighted));
                    self.initialized.push((x, z));
                    self.dirty.column((x, z));
                }
                Task::FinishLightChunk((x, z)) => {
                    if !self.status.contains_key(&(x, z)) {
                        continue;
                    }
                    self.status.insert((x, z), Status::Lit);
                    self.touched.push((x, z));
                    self.lit.push((x, z));
                    self.dirty.column((x, z));
                }
                _ => {}
            }
        }
    }
}
