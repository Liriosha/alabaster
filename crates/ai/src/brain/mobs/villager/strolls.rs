use calcite_random::RandomSource;

use crate::brain::behavior::{BrainView, Conditions, Trigger};
use crate::brain::keys::{CANT_REACH_WALK_TARGET_SINCE, WALK_TARGET};
use crate::brain::kinds::MemoryKind;
use crate::brain::memory::{
    GlobalPos, Memory, MemoryStatus, PositionTracker, Positions, WalkTarget,
};
use crate::brain::vec::block_of;
use crate::brain::view::BrainMob;
use crate::controls::Controlled;
use crate::goals::{
    VillageView, is_village, land_random_pos, land_random_pos_weighted, pos_towards,
    section_closest_to_village,
};

use super::poi::closer_to_center_than;

const TO_POI_INTERVAL: i64 = 80;
const AROUND_POI_INTERVAL: i64 = 180;
const AROUND_POI_HORIZONTAL: i32 = 8;
const AROUND_POI_VERTICAL: i32 = 6;
const TO_POI_LIST_INTERVAL: i64 = 100;
const VILLAGE_STROLL_HORIZONTAL: i32 = 10;
const VILLAGE_STROLL_VERTICAL: i32 = 7;
const VILLAGE_SECTION_RADIUS: i32 = 2;
const SECTION_SHIFT: i32 = 4;
const SECTION_CENTER: i32 = 8;
const TOWARDS_SPREAD: f64 = std::f32::consts::FRAC_PI_2 as f64;

fn walk_to_block(pos: [i32; 3], speed: f32, close_enough: i32) -> WalkTarget {
    WalkTarget {
        target: PositionTracker::Block(pos),
        speed,
        close_enough,
    }
}

fn walk_to_point(point: [f64; 3], speed: f32, close_enough: i32) -> WalkTarget {
    walk_to_block(block_of(point), speed, close_enough)
}

fn near_poi<C: BrainMob>(mob: &C, at: &GlobalPos, distance: i32) -> bool {
    at.dimension == mob.dimension()
        && closer_to_center_than(at.pos, mob.body().position(), f64::from(distance))
}

pub struct StrollToPoi {
    memory: Memory<GlobalPos>,
    speed: f32,
    close_enough: i32,
    max_distance: i32,
    next_ok_start: i64,
    conditions: [(MemoryKind, MemoryStatus); 2],
}

impl StrollToPoi {
    pub fn new(
        memory: Memory<GlobalPos>,
        speed: f32,
        close_enough: i32,
        max_distance: i32,
    ) -> StrollToPoi {
        let conditions = [
            (MemoryKind::WalkTarget, MemoryStatus::Registered),
            (memory.kind, MemoryStatus::ValuePresent),
        ];
        StrollToPoi {
            memory,
            speed,
            close_enough,
            max_distance,
            next_ok_start: 0,
            conditions,
        }
    }
}

impl<C: BrainMob> Trigger<C> for StrollToPoi {
    fn conditions(&self) -> &Conditions {
        &self.conditions
    }

    fn run(&mut self, mob: &mut C, time: i64) -> bool {
        let Some(at) = mob.memories().get(self.memory).cloned() else {
            return false;
        };
        if !near_poi(mob, &at, self.max_distance) {
            return false;
        }
        if time <= self.next_ok_start {
            return true;
        }
        mob.memories_mut().set(
            WALK_TARGET,
            walk_to_block(at.pos, self.speed, self.close_enough),
        );
        self.next_ok_start = time + TO_POI_INTERVAL;
        true
    }
}

pub struct StrollAroundPoi {
    memory: Memory<GlobalPos>,
    speed: f32,
    max_distance: i32,
    next_ok_start: i64,
    conditions: [(MemoryKind, MemoryStatus); 2],
}

impl StrollAroundPoi {
    pub fn new(memory: Memory<GlobalPos>, speed: f32, max_distance: i32) -> StrollAroundPoi {
        let conditions = [
            (MemoryKind::WalkTarget, MemoryStatus::Registered),
            (memory.kind, MemoryStatus::ValuePresent),
        ];
        StrollAroundPoi {
            memory,
            speed,
            max_distance,
            next_ok_start: 0,
            conditions,
        }
    }
}

impl<C: BrainMob> Trigger<C> for StrollAroundPoi {
    fn conditions(&self) -> &Conditions {
        &self.conditions
    }

    fn run(&mut self, mob: &mut C, time: i64) -> bool {
        let Some(at) = mob.memories().get(self.memory).cloned() else {
            return false;
        };
        if !near_poi(mob, &at, self.max_distance) {
            return false;
        }
        if time <= self.next_ok_start {
            return true;
        }
        let target = land_random_pos(mob, AROUND_POI_HORIZONTAL, AROUND_POI_VERTICAL);
        mob.memories_mut().set_or_erase(
            WALK_TARGET,
            target.map(|point| walk_to_point(point, self.speed, 1)),
        );
        self.next_ok_start = time + AROUND_POI_INTERVAL;
        true
    }
}

pub struct StrollToPoiList {
    list: Memory<Positions>,
    speed: f32,
    close_enough: i32,
    max_distance: i32,
    stay_close_to: Memory<GlobalPos>,
    next_ok_start: i64,
    conditions: [(MemoryKind, MemoryStatus); 3],
}

impl StrollToPoiList {
    pub fn new(
        list: Memory<Positions>,
        speed: f32,
        close_enough: i32,
        max_distance: i32,
        stay_close_to: Memory<GlobalPos>,
    ) -> StrollToPoiList {
        let conditions = [
            (MemoryKind::WalkTarget, MemoryStatus::Registered),
            (list.kind, MemoryStatus::ValuePresent),
            (stay_close_to.kind, MemoryStatus::ValuePresent),
        ];
        StrollToPoiList {
            list,
            speed,
            close_enough,
            max_distance,
            stay_close_to,
            next_ok_start: 0,
            conditions,
        }
    }
}

impl<C: BrainMob> Trigger<C> for StrollToPoiList {
    fn conditions(&self) -> &Conditions {
        &self.conditions
    }

    fn run(&mut self, mob: &mut C, time: i64) -> bool {
        let (Some(list), Some(stay)) = (
            mob.memories().get(self.list).cloned(),
            mob.memories().get(self.stay_close_to).cloned(),
        ) else {
            return false;
        };
        if list.0.is_empty() {
            return false;
        }
        let target =
            list.0[mob.level_random().next_int_bounded(list.0.len() as i32) as usize].clone();
        let close = closer_to_center_than(
            stay.pos,
            mob.body().position(),
            f64::from(self.max_distance),
        );
        if target.dimension != mob.dimension() || !close {
            return false;
        }
        if time > self.next_ok_start {
            mob.memories_mut().set(
                WALK_TARGET,
                walk_to_block(target.pos, self.speed, self.close_enough),
            );
            self.next_ok_start = time + TO_POI_LIST_INTERVAL;
        }
        true
    }
}

pub struct VillageBoundRandomStroll {
    speed: f32,
    horizontal: i32,
    vertical: i32,
}

impl VillageBoundRandomStroll {
    pub fn new(speed: f32) -> VillageBoundRandomStroll {
        VillageBoundRandomStroll::within(speed, VILLAGE_STROLL_HORIZONTAL, VILLAGE_STROLL_VERTICAL)
    }

    pub fn within(speed: f32, horizontal: i32, vertical: i32) -> VillageBoundRandomStroll {
        VillageBoundRandomStroll {
            speed,
            horizontal,
            vertical,
        }
    }

    fn target<C: BrainMob + VillageView>(&self, mob: &mut C) -> Option<[f64; 3]> {
        let block = mob.body().block_position();
        if is_village(mob, block) {
            return land_random_pos(mob, self.horizontal, self.vertical);
        }
        let section = block.map(|axis| axis >> SECTION_SHIFT);
        match section_closest_to_village(mob, section, VILLAGE_SECTION_RADIUS) {
            Some(optimal) => {
                let [x, y, z] = optimal.map(|axis| (axis << SECTION_SHIFT) + SECTION_CENTER);
                let towards = [f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5];
                pos_towards(mob, self.horizontal, self.vertical, towards, TOWARDS_SPREAD)
            }
            None => land_random_pos(mob, self.horizontal, self.vertical),
        }
    }
}

const WALK_ABSENT: [(MemoryKind, MemoryStatus); 1] =
    [(MemoryKind::WalkTarget, MemoryStatus::ValueAbsent)];

impl<C: BrainMob + VillageView> Trigger<C> for VillageBoundRandomStroll {
    fn conditions(&self) -> &Conditions {
        &WALK_ABSENT
    }

    fn run(&mut self, mob: &mut C, _time: i64) -> bool {
        let target = self.target(mob);
        mob.memories_mut().set_or_erase(
            WALK_TARGET,
            target.map(|point| walk_to_point(point, self.speed, 0)),
        );
        true
    }
}

pub trait PoiReleaser: BrainMob {
    fn release_poi_memory(&mut self, memory: MemoryKind);
}

const BLOCK_MEMORY_HORIZONTAL: i32 = 15;
const BLOCK_MEMORY_VERTICAL: i32 = 7;
const BLOCK_MEMORY_TRIES: i32 = 1000;

fn manhattan(a: [i32; 3], b: [i32; 3]) -> i32 {
    (0..3).map(|axis| (a[axis] - b[axis]).abs()).sum()
}

pub struct SetWalkTargetFromBlockMemory {
    memory: Memory<GlobalPos>,
    speed: f32,
    close_enough: i32,
    too_far: i32,
    too_long_unreachable: i64,
    conditions: [(MemoryKind, MemoryStatus); 3],
}

impl SetWalkTargetFromBlockMemory {
    pub fn new(
        memory: Memory<GlobalPos>,
        speed: f32,
        close_enough: i32,
        too_far: i32,
        too_long_unreachable: i64,
    ) -> SetWalkTargetFromBlockMemory {
        let conditions = [
            (
                MemoryKind::CantReachWalkTargetSince,
                MemoryStatus::Registered,
            ),
            (MemoryKind::WalkTarget, MemoryStatus::ValueAbsent),
            (memory.kind, MemoryStatus::ValuePresent),
        ];
        SetWalkTargetFromBlockMemory {
            memory,
            speed,
            close_enough,
            too_far,
            too_long_unreachable,
            conditions,
        }
    }

    fn give_up<C: PoiReleaser>(&self, mob: &mut C, time: i64) {
        mob.release_poi_memory(self.memory.kind);
        mob.memories_mut().erase(self.memory.kind);
        mob.memories_mut().set(CANT_REACH_WALK_TARGET_SINCE, time);
    }

    fn reachable<C: PoiReleaser>(&self, mob: &C, at: &GlobalPos) -> bool {
        let since = mob.memories().get_copy(CANT_REACH_WALK_TARGET_SINCE);
        at.dimension == mob.dimension()
            && since
                .is_none_or(|since| BrainView::game_time(mob) - since <= self.too_long_unreachable)
    }

    fn towards<C: PoiReleaser>(&self, mob: &mut C, target: [i32; 3]) -> Option<[f64; 3]> {
        let bottom = [
            f64::from(target[0]) + 0.5,
            f64::from(target[1]),
            f64::from(target[2]) + 0.5,
        ];
        let mut tries = 0;
        loop {
            let found = pos_towards(
                mob,
                BLOCK_MEMORY_HORIZONTAL,
                BLOCK_MEMORY_VERTICAL,
                bottom,
                TOWARDS_SPREAD,
            );
            tries += 1;
            if tries == BLOCK_MEMORY_TRIES {
                return None;
            }
            if let Some(point) = found
                && manhattan(block_of(point), mob.body().block_position()) <= self.too_far
            {
                return Some(point);
            }
        }
    }
}

impl<C: PoiReleaser> Trigger<C> for SetWalkTargetFromBlockMemory {
    fn conditions(&self) -> &Conditions {
        &self.conditions
    }

    fn run(&mut self, mob: &mut C, time: i64) -> bool {
        let Some(at) = mob.memories().get(self.memory).cloned() else {
            return false;
        };
        if !self.reachable(mob, &at) {
            self.give_up(mob, time);
            return true;
        }
        let distance = manhattan(at.pos, mob.body().block_position());
        if distance > self.too_far {
            match self.towards(mob, at.pos) {
                Some(point) => mob.memories_mut().set(
                    WALK_TARGET,
                    walk_to_point(point, self.speed, self.close_enough),
                ),
                None => self.give_up(mob, time),
            }
        } else if distance > self.close_enough {
            mob.memories_mut().set(
                WALK_TARGET,
                walk_to_block(at.pos, self.speed, self.close_enough),
            );
        }
        true
    }
}

pub struct GoToClosestVillage {
    speed: f32,
    close_enough: i32,
}

impl GoToClosestVillage {
    pub fn new(speed: f32, close_enough: i32) -> GoToClosestVillage {
        GoToClosestVillage {
            speed,
            close_enough,
        }
    }
}

const CLOSEST_VILLAGE_TRIES: i32 = 5;

fn section_of(block: [i32; 3]) -> [i32; 3] {
    block.map(|axis| axis >> SECTION_SHIFT)
}

impl<C: BrainMob + VillageView> Trigger<C> for GoToClosestVillage {
    fn conditions(&self) -> &Conditions {
        &WALK_ABSENT
    }

    fn run(&mut self, mob: &mut C, _time: i64) -> bool {
        let block = mob.body().block_position();
        if is_village(mob, block) {
            return false;
        }
        let here = mob.sections_to_village(section_of(block));
        let mut target = None;
        for _ in 0..CLOSEST_VILLAGE_TRIES {
            let weigh =
                |mob: &mut C, pos: [i32; 3]| -f64::from(mob.sections_to_village(section_of(pos)));
            let Some(land) = land_random_pos_weighted(
                mob,
                BLOCK_MEMORY_HORIZONTAL,
                BLOCK_MEMORY_VERTICAL,
                weigh,
            ) else {
                continue;
            };
            let distance = mob.sections_to_village(section_of(block_of(land)));
            if distance < here {
                target = Some(land);
                break;
            }
            if distance == here {
                target = Some(land);
            }
        }
        if let Some(point) = target {
            mob.memories_mut().set(
                WALK_TARGET,
                walk_to_point(point, self.speed, self.close_enough),
            );
        }
        true
    }
}
