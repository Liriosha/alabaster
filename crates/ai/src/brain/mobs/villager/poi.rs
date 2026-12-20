use std::collections::HashMap;

use calcite_java::{block_pos_hash, hash_map_order};
use calcite_random::RandomSource;

use crate::brain::behavior::{Conditions, Trigger};
use crate::brain::kinds::MemoryKind;
use crate::brain::memory::{GlobalPos, Memory, MemoryStatus};
use crate::brain::poi_sensors::hash_set_order;

use super::view::{PoiKinds, VillagerView};

const SCAN_RANGE: i32 = 48;
const BATCH_SIZE: usize = 5;
const SCAN_JITTER: i32 = 20;
const SCAN_INTERVAL: i64 = 20;
const RETRY_JITTER: i32 = 40;
const RETRY_MIN_INCREASE: i32 = 40;
const MAX_RETRY_DELAY: i32 = 400;
const RETRY_VALIDITY: i64 = 400;
const VALIDATE_DISTANCE: f64 = 16.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PoiCheck {
    Any,
    FreeBed,
}

struct Retry {
    previous: i64,
    next: i64,
    delay: i32,
}

impl Retry {
    fn new(random: &mut impl RandomSource, time: i64) -> Retry {
        let mut retry = Retry {
            previous: 0,
            next: 0,
            delay: 0,
        };
        retry.mark_attempt(random, time);
        retry
    }

    fn mark_attempt(&mut self, random: &mut impl RandomSource, time: i64) {
        self.previous = time;
        let suggested = self.delay + random.next_int_bounded(RETRY_JITTER) + RETRY_MIN_INCREASE;
        self.delay = suggested.min(MAX_RETRY_DELAY);
        self.next = time + i64::from(self.delay);
    }

    fn still_valid(&self, time: i64) -> bool {
        time - self.previous < RETRY_VALIDITY
    }

    fn should_retry(&self, time: i64) -> bool {
        time >= self.next
    }
}

pub struct AcquirePoi {
    kinds: PoiKinds,
    memory: Memory<GlobalPos>,
    only_if_adult: bool,
    event: Option<u8>,
    check: PoiCheck,
    conditions: Vec<(MemoryKind, MemoryStatus)>,
    next_scheduled_start: i64,
    batch_cache: HashMap<[i32; 3], Retry>,
}

impl AcquirePoi {
    pub fn new(
        kinds: PoiKinds,
        memory: Memory<GlobalPos>,
        only_if_adult: bool,
        event: Option<u8>,
        check: PoiCheck,
    ) -> AcquirePoi {
        AcquirePoi::validating(kinds, memory, memory, only_if_adult, event, check)
    }

    pub fn validating(
        kinds: PoiKinds,
        validate: Memory<GlobalPos>,
        memory: Memory<GlobalPos>,
        only_if_adult: bool,
        event: Option<u8>,
        check: PoiCheck,
    ) -> AcquirePoi {
        let mut conditions = vec![(validate.kind, MemoryStatus::ValueAbsent)];
        if validate.kind != memory.kind {
            conditions.push((memory.kind, MemoryStatus::ValueAbsent));
        }
        AcquirePoi {
            kinds,
            memory,
            only_if_adult,
            event,
            check,
            conditions,
            next_scheduled_start: 0,
            batch_cache: HashMap::new(),
        }
    }

    fn cache_test(&mut self, random: &mut impl RandomSource, pos: [i32; 3], time: i64) -> bool {
        let Some(retry) = self.batch_cache.get_mut(&pos) else {
            return true;
        };
        if !retry.should_retry(time) {
            return false;
        }
        retry.mark_attempt(random, time);
        true
    }

    fn candidates<C: VillagerView>(&mut self, mob: &mut C, time: i64) -> Vec<([i32; 3], u16)> {
        let center = mob.block_position();
        let in_range = mob.pois_with_space(&self.kinds, center, SCAN_RANGE);
        let mut passed = Vec::new();
        for (pos, kind) in in_range {
            if self.cache_test(mob.level_random(), pos, time) {
                passed.push((pos, kind));
            }
        }
        passed.sort_by_key(|(pos, _)| distance_sqr(*pos, center));
        passed.truncate(BATCH_SIZE);
        passed.retain(|(pos, _)| {
            self.check == PoiCheck::Any || mob.bed_occupied(*pos) == Some(false)
        });
        pair_set_order(mob, passed)
    }

    fn acquire<C: VillagerView>(&mut self, mob: &mut C, target: [i32; 3]) {
        let at = GlobalPos {
            dimension: mob.dimension(),
            pos: target,
        };
        if mob.poi_type(&at).is_none() {
            return;
        }
        mob.take_poi(&self.kinds, target);
        mob.memories_mut().set(self.memory, at);
        if let Some(event) = self.event {
            mob.entity_event(mob.me(), event);
        }
        self.batch_cache.clear();
        mob.note_poi_update(target);
    }

    fn remember_failures<C: VillagerView>(
        &mut self,
        mob: &mut C,
        pois: Vec<([i32; 3], u16)>,
        time: i64,
    ) {
        for (pos, _) in pois {
            self.batch_cache
                .entry(pos)
                .or_insert_with(|| Retry::new(mob.level_random(), time));
        }
    }
}

fn distance_sqr(pos: [i32; 3], center: [i32; 3]) -> i64 {
    (0..3)
        .map(|axis| i64::from(pos[axis] - center[axis]).pow(2))
        .sum()
}

fn pair_set_order<C: VillagerView>(mob: &C, pairs: Vec<([i32; 3], u16)>) -> Vec<([i32; 3], u16)> {
    let mut unique: Vec<([i32; 3], u16)> = Vec::new();
    for pair in pairs {
        if !unique.contains(&pair) {
            unique.push(pair);
        }
    }
    let hashes: Vec<i32> = unique
        .iter()
        .map(|&(pos, kind)| pair_hash(mob.poi_type_hash(kind), pos))
        .collect();
    hash_map_order(&hashes)
        .into_iter()
        .map(|index| unique[index])
        .collect()
}

fn pair_hash(kind_hash: i32, pos: [i32; 3]) -> i32 {
    31i32
        .wrapping_add(kind_hash)
        .wrapping_mul(31)
        .wrapping_add(block_pos_hash(pos))
}

fn find_path_to_pois<C: VillagerView>(
    mob: &mut C,
    pois: &[([i32; 3], u16)],
) -> Option<([i32; 3], bool)> {
    let mut range = 1;
    let mut targets = Vec::new();
    for &(pos, kind) in pois {
        range = mob.poi_valid_range(kind).max(range);
        targets.push(pos);
    }
    mob.path_to_any(&hash_set_order(targets), range)
}

impl<C: VillagerView> Trigger<C> for AcquirePoi {
    fn conditions(&self) -> &Conditions {
        &self.conditions
    }

    fn run(&mut self, mob: &mut C, time: i64) -> bool {
        if self.only_if_adult && mob.baby() {
            return false;
        }
        if self.next_scheduled_start == 0 {
            self.next_scheduled_start =
                mob.game_time() + i64::from(mob.level_random().next_int_bounded(SCAN_JITTER));
            return false;
        }
        if mob.game_time() < self.next_scheduled_start {
            return false;
        }
        self.next_scheduled_start =
            time + SCAN_INTERVAL + i64::from(mob.level_random().next_int_bounded(SCAN_JITTER));
        self.batch_cache.retain(|_, retry| retry.still_valid(time));
        let pois = self.candidates(mob, time);
        let path = if pois.is_empty() {
            None
        } else {
            find_path_to_pois(mob, &pois)
        };
        match path {
            Some((target, true)) => self.acquire(mob, target),
            _ => self.remember_failures(mob, pois, time),
        }
        true
    }
}

pub struct ValidateNearbyPoi {
    kinds: PoiKinds,
    memory: Memory<GlobalPos>,
    conditions: [(MemoryKind, MemoryStatus); 1],
}

impl ValidateNearbyPoi {
    pub fn new(kinds: PoiKinds, memory: Memory<GlobalPos>) -> ValidateNearbyPoi {
        ValidateNearbyPoi {
            kinds,
            memory,
            conditions: [(memory.kind, MemoryStatus::ValuePresent)],
        }
    }
}

pub fn closer_to_center_than(pos: [i32; 3], point: [f64; 3], distance: f64) -> bool {
    let sqr: f64 = (0..3)
        .map(|axis| (f64::from(pos[axis]) + 0.5 - point[axis]).powi(2))
        .sum();
    sqr < distance * distance
}

impl<C: VillagerView> Trigger<C> for ValidateNearbyPoi {
    fn conditions(&self) -> &Conditions {
        &self.conditions
    }

    fn run(&mut self, mob: &mut C, _time: i64) -> bool {
        let Some(at) = mob.memories().get(self.memory).cloned() else {
            return false;
        };
        if at.dimension != mob.dimension()
            || !closer_to_center_than(at.pos, mob.position(), VALIDATE_DISTANCE)
        {
            return false;
        }
        if !mob.poi_type(&at).is_some_and(|kind| self.kinds.test(kind)) {
            mob.memories_mut().erase(self.memory.kind);
        } else if mob.bed_occupied(at.pos) == Some(true) && !mob.sleeping() {
            mob.memories_mut().erase(self.memory.kind);
            if !mob.villager_sleeping_in(at.pos) {
                mob.release_poi(&at);
                mob.note_poi_update(at.pos);
            }
        }
        true
    }
}
