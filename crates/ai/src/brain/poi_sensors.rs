use std::collections::HashMap;

use calcite_java::{block_pos_hash, hash_map_order};
use calcite_random::RandomSource;

use super::keys::{NEAREST_BED, SECONDARY_JOB_SITE};
use super::kinds::MemoryKind;
use super::memory::{GlobalPos, Positions};
use super::sensor::Sensor;
use super::view::BrainBody;

const BED_SCAN_RATE: i32 = 20;
const BED_RANGE: i32 = 48;
const BED_BATCH: i32 = 5;
const BED_CACHE_TIMEOUT: i64 = 40;
const BED_JITTER: i32 = 20;
const SECONDARY_SCAN_RATE: i32 = 40;
const SECONDARY_HORIZONTAL: i32 = 4;
const SECONDARY_VERTICAL: i32 = 2;

pub trait BedSeer: BrainBody {
    fn homes_in_range(&mut self, radius: i32) -> Vec<([i32; 3], i32)>;

    fn path_to_any(&mut self, targets: &[[i32; 3]], reach: i32) -> Option<([i32; 3], bool)>;

    fn poi_at(&mut self, pos: [i32; 3]) -> bool;
}

pub trait SecondaryPoiSeer: BrainBody {
    fn secondary_poi_at(&self, pos: [i32; 3]) -> bool;
}

pub fn hash_set_order(positions: Vec<[i32; 3]>) -> Vec<[i32; 3]> {
    let mut unique: Vec<[i32; 3]> = Vec::new();
    for pos in positions {
        if !unique.contains(&pos) {
            unique.push(pos);
        }
    }
    let hashes: Vec<i32> = unique.iter().map(|&pos| block_pos_hash(pos)).collect();
    hash_map_order(&hashes)
        .into_iter()
        .map(|index| unique[index])
        .collect()
}

#[derive(Default)]
pub struct NearestBedSensor {
    cache: HashMap<[i32; 3], i64>,
    tried: i32,
    last_update: i64,
}

impl NearestBedSensor {
    fn tested(&mut self, pos: [i32; 3]) -> bool {
        if self.cache.contains_key(&pos) {
            return false;
        }
        self.tried += 1;
        if self.tried >= BED_BATCH {
            return false;
        }
        self.cache.insert(pos, self.last_update + BED_CACHE_TIMEOUT);
        true
    }
}

impl<C: BedSeer> Sensor<C> for NearestBedSensor {
    fn scan_rate(&self) -> i32 {
        BED_SCAN_RATE
    }

    fn requires(&self) -> Vec<MemoryKind> {
        vec![MemoryKind::NearestBed]
    }

    fn sense(&mut self, mob: &mut C) {
        if !mob.baby() {
            return;
        }
        self.tried = 0;
        self.last_update =
            mob.game_time() + i64::from(mob.level_random().next_int_bounded(BED_JITTER));
        let homes = mob.homes_in_range(BED_RANGE);
        let mut range = 1;
        let mut accepted = Vec::new();
        for (pos, valid_range) in homes {
            if self.tested(pos) {
                range = valid_range.max(range);
                accepted.push(pos);
            }
        }
        let path = if accepted.is_empty() {
            None
        } else {
            mob.path_to_any(&hash_set_order(accepted), range)
        };
        match path {
            Some((target, true)) => {
                if mob.poi_at(target) {
                    mob.memories_mut().set(NEAREST_BED, target);
                }
            }
            _ if self.tried < BED_BATCH => {
                let last_update = self.last_update;
                self.cache.retain(|_, until| *until >= last_update);
            }
            _ => {}
        }
    }
}

pub struct SecondaryPoiSensor;

impl<C: SecondaryPoiSeer> Sensor<C> for SecondaryPoiSensor {
    fn scan_rate(&self) -> i32 {
        SECONDARY_SCAN_RATE
    }

    fn requires(&self) -> Vec<MemoryKind> {
        vec![MemoryKind::SecondaryJobSite]
    }

    fn sense(&mut self, mob: &mut C) {
        let [cx, cy, cz] = mob.block_position();
        let dimension = mob.dimension();
        let mut sites = Vec::new();
        for x in -SECONDARY_HORIZONTAL..=SECONDARY_HORIZONTAL {
            for y in -SECONDARY_VERTICAL..=SECONDARY_VERTICAL {
                for z in -SECONDARY_HORIZONTAL..=SECONDARY_HORIZONTAL {
                    let pos = [cx + x, cy + y, cz + z];
                    if mob.secondary_poi_at(pos) {
                        sites.push(GlobalPos {
                            dimension: dimension.clone(),
                            pos,
                        });
                    }
                }
            }
        }
        if sites.is_empty() {
            mob.memories_mut().erase(MemoryKind::SecondaryJobSite);
        } else {
            mob.memories_mut().set(SECONDARY_JOB_SITE, Positions(sites));
        }
    }
}
