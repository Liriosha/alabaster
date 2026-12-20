use crate::path_type::PathType;
use crate::pos::{as_long, block_of_long, mix, unmix};
use crate::tuning::tuning;

const EMPTY: u64 = 0;
const CHUNK_SHIFT: i32 = 4;

#[derive(Clone, PartialEq, Eq)]
pub struct PathTypeCache {
    slots: Vec<u64>,
    mask: u64,
    stale: Vec<u64>,
    stale_count: usize,
    log: Option<Vec<(u64, u8)>>,
}

impl Default for PathTypeCache {
    fn default() -> PathTypeCache {
        let size = tuning().cache.size;
        PathTypeCache {
            slots: vec![EMPTY; size],
            mask: size as u64 - 1,
            stale: vec![0; size.div_ceil(64)],
            stale_count: 0,
            log: None,
        }
    }
}

impl PathTypeCache {
    pub fn recorder() -> PathTypeCache {
        PathTypeCache {
            log: Some(Vec::new()),
            ..PathTypeCache::default()
        }
    }

    pub fn get_or_compute(
        &mut self,
        x: i32,
        y: i32,
        z: i32,
        compute: impl FnOnce() -> PathType,
    ) -> PathType {
        let mixed = mix(as_long(x, y, z)) as u64;
        let index = (mixed & self.mask) as usize;
        let slot = self.slots[index];
        let path_type = if self.holds(slot, mixed) {
            PathType::from_id((slot & self.mask) as u8 - 1).expect("the cache stores path types")
        } else {
            let computed = compute();
            self.store(index, mixed, computed.id());
            computed
        };
        if let Some(log) = &mut self.log {
            log.push((mixed, path_type.id()));
        }
        path_type
    }

    fn holds(&self, slot: u64, mixed: u64) -> bool {
        slot & !self.mask == mixed & !self.mask && slot & self.mask != EMPTY
    }

    fn store(&mut self, index: usize, mixed: u64, id: u8) {
        self.set_stale(index, false);
        self.slots[index] = mixed & !self.mask | (u64::from(id) + 1);
    }

    fn set_stale(&mut self, index: usize, stale: bool) {
        let bit = 1 << (index % 64);
        let was = self.stale[index / 64] & bit != 0;
        if was == stale {
            return;
        }
        self.stale[index / 64] ^= bit;
        if stale {
            self.stale_count += 1;
        } else {
            self.stale_count -= 1;
        }
    }

    pub fn invalidate(&mut self, x: i32, y: i32, z: i32) {
        let mixed = mix(as_long(x, y, z)) as u64;
        let index = (mixed & self.mask) as usize;
        if self.slots[index] & !self.mask == mixed & !self.mask {
            self.slots[index] &= !self.mask;
            self.set_stale(index, false);
        }
    }

    pub fn mark_changed(&mut self, x: i32, y: i32, z: i32) {
        let mixed = mix(as_long(x, y, z)) as u64;
        let index = (mixed & self.mask) as usize;
        if self.holds(self.slots[index], mixed) {
            self.set_stale(index, true);
        }
    }

    pub fn mark_chunk(&mut self, chunk_x: i32, chunk_z: i32) {
        for index in 0..self.slots.len() {
            let slot = self.slots[index];
            if slot & self.mask == EMPTY {
                continue;
            }
            let [x, _, z] = block_of_long(unmix((slot & !self.mask | index as u64) as i64));
            if x >> CHUNK_SHIFT == chunk_x && z >> CHUNK_SHIFT == chunk_z {
                self.set_stale(index, true);
            }
        }
    }

    pub fn mark_all(&mut self) {
        for index in 0..self.slots.len() {
            if self.slots[index] & self.mask != EMPTY {
                self.set_stale(index, true);
            }
        }
    }

    pub fn is_fresh(&self) -> bool {
        self.stale_count == 0
    }

    pub fn replay(&mut self, recorder: &PathTypeCache) {
        for &(mixed, id) in recorder.log.iter().flatten() {
            let index = (mixed & self.mask) as usize;
            if !self.holds(self.slots[index], mixed) {
                self.store(index, mixed, id);
            }
        }
    }

    pub fn record_from(&mut self, level: &PathTypeCache) {
        self.slots.copy_from_slice(&level.slots);
        self.stale.copy_from_slice(&level.stale);
        self.stale_count = level.stale_count;
        self.log.get_or_insert_with(Vec::new).clear();
    }
}
