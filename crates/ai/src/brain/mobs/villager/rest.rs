use std::collections::HashMap;

use calcite_random::RandomSource;

use crate::brain::Activity;
use crate::brain::behavior::{Conditions, Task, Trigger};
use crate::brain::behaviors::{DoorUserView, close_doors_passed_through};
use crate::brain::keys::{HOME, LAST_SLEPT, LAST_WOKEN, NEAREST_BED, WALK_TARGET};
use crate::brain::kinds::MemoryKind;
use crate::brain::memory::{GlobalPos, MemoryStatus, PositionTracker, WalkTarget};
use crate::brain::poi_sensors::hash_set_order;

use super::poi::closer_to_center_than;
use super::view::VillagerView;

const WOKEN_COOLDOWN: i64 = 100;
const RESTART_DELAY: i64 = 40;
const BED_REACH: f64 = 2.0;
const SLEEP_REACH: f64 = 1.14;
const SLEEP_HEIGHT: f64 = 0.4;
const HOME_RANGE: i32 = 48;
const HOME_RATE: i64 = 20;
const HOME_JITTER: i32 = 20;
const HOME_BATCH: i32 = 5;
const HOME_CACHE_TIMEOUT: i64 = 40;
const HOME_OK_DISTANCE_SQR: i64 = 4;
const BED_TIME: i32 = 100;
const MIN_JUMPS: i32 = 3;
const EXTRA_JUMPS: i32 = 4;
const JUMP_COOLDOWN: i32 = 5;

pub trait RestView: VillagerView + DoorUserView {
    fn passenger(&self) -> bool;

    fn start_sleeping(&mut self, bed: [i32; 3]) -> bool;

    fn stop_sleeping(&mut self);

    fn homes_around(&mut self, radius: i32) -> Vec<([i32; 3], i32)>;

    fn sky_visible(&self, pos: [i32; 3]) -> bool;

    fn can_stand_on(&self, pos: [i32; 3]) -> bool;

    fn fits(&self) -> bool;

    fn shuffle_blocks(&mut self, blocks: &mut [[i32; 3]]);

    fn jumpable_bed(&self, pos: [i32; 3]) -> bool;

    fn jump(&mut self);
}

fn walk_to(pos: [i32; 3], speed: f32, close_enough: i32) -> WalkTarget {
    WalkTarget {
        target: PositionTracker::Block(pos),
        speed,
        close_enough,
    }
}

#[derive(Default)]
pub struct SleepInBed {
    next_ok_start: i64,
}

const SLEEP_CONDITIONS: [(MemoryKind, MemoryStatus); 5] = [
    (MemoryKind::Home, MemoryStatus::ValuePresent),
    (MemoryKind::LastWoken, MemoryStatus::Registered),
    (MemoryKind::LastSlept, MemoryStatus::Registered),
    (MemoryKind::WalkTarget, MemoryStatus::Registered),
    (
        MemoryKind::CantReachWalkTargetSince,
        MemoryStatus::Registered,
    ),
];

fn recently_woken<C: RestView>(mob: &C) -> bool {
    mob.memories().get_copy(LAST_WOKEN).is_some_and(|woken| {
        let since = mob.game_time() - woken;
        since > 0 && since < WOKEN_COOLDOWN
    })
}

impl<C: RestView> Task<C> for SleepInBed {
    fn entry_condition(&self) -> &Conditions {
        &SLEEP_CONDITIONS
    }

    fn check_extra_start_conditions(&mut self, mob: &mut C) -> bool {
        if mob.passenger() {
            return false;
        }
        let Some(home) = mob.memories().get(HOME).cloned() else {
            return false;
        };
        if mob.dimension() != home.dimension || recently_woken(mob) {
            return false;
        }
        closer_to_center_than(home.pos, mob.position(), BED_REACH)
            && mob.bed_occupied(home.pos) == Some(false)
    }

    fn can_still_use(&mut self, mob: &mut C, _time: i64) -> bool {
        let Some(bed) = mob.memories().get(HOME).map(|home| home.pos) else {
            return false;
        };
        let position = mob.position();
        mob.mind().is_active(Activity::Rest)
            && position[1] > f64::from(bed[1]) + SLEEP_HEIGHT
            && closer_to_center_than(bed, position, SLEEP_REACH)
    }

    fn times_out(&self) -> bool {
        false
    }

    fn start(&mut self, mob: &mut C, time: i64) {
        if time <= self.next_ok_start {
            return;
        }
        close_doors_passed_through(mob, None, None);
        let bed = mob
            .memories()
            .get(HOME)
            .map(|home| home.pos)
            .expect("the entry condition holds a home");
        if mob.start_sleeping(bed) {
            mob.memories_mut().set(LAST_SLEPT, time);
        }
        mob.memories_mut().erase(MemoryKind::WalkTarget);
        mob.memories_mut()
            .erase(MemoryKind::CantReachWalkTargetSince);
    }

    fn stop(&mut self, mob: &mut C, time: i64) {
        if mob.sleeping() {
            mob.stop_sleeping();
            self.next_ok_start = time + RESTART_DELAY;
        }
    }
}

pub struct WakeUp;

impl<C: RestView> Trigger<C> for WakeUp {
    fn conditions(&self) -> &Conditions {
        &[]
    }

    fn run(&mut self, mob: &mut C, _time: i64) -> bool {
        if mob.mind().is_active(Activity::Rest) || !mob.sleeping() {
            return false;
        }
        mob.stop_sleeping();
        true
    }
}

pub struct SetClosestHomeAsWalkTarget {
    speed: f32,
    cache: HashMap<[i32; 3], i64>,
    tried: i32,
    last_update: i64,
}

impl SetClosestHomeAsWalkTarget {
    pub fn new(speed: f32) -> SetClosestHomeAsWalkTarget {
        SetClosestHomeAsWalkTarget {
            speed,
            cache: HashMap::new(),
            tried: 0,
            last_update: 0,
        }
    }

    fn tested(&mut self, pos: [i32; 3]) -> bool {
        if self.cache.contains_key(&pos) {
            return false;
        }
        self.tried += 1;
        if self.tried >= HOME_BATCH {
            return false;
        }
        self.cache
            .insert(pos, self.last_update + HOME_CACHE_TIMEOUT);
        true
    }
}

fn distance_sqr(a: [i32; 3], b: [i32; 3]) -> i64 {
    (0..3).map(|axis| i64::from(a[axis] - b[axis]).pow(2)).sum()
}

const HOME_CONDITIONS: [(MemoryKind, MemoryStatus); 2] = [
    (MemoryKind::WalkTarget, MemoryStatus::ValueAbsent),
    (MemoryKind::Home, MemoryStatus::ValueAbsent),
];

impl<C: RestView> Trigger<C> for SetClosestHomeAsWalkTarget {
    fn conditions(&self) -> &Conditions {
        &HOME_CONDITIONS
    }

    fn run(&mut self, mob: &mut C, _time: i64) -> bool {
        if mob.game_time() - self.last_update < HOME_RATE {
            return false;
        }
        let center = mob.block_position();
        let homes = mob.homes_around(HOME_RANGE);
        let closest = homes
            .iter()
            .map(|&(pos, _)| distance_sqr(pos, center))
            .min();
        if closest.is_none_or(|closest| closest <= HOME_OK_DISTANCE_SQR) {
            return false;
        }
        self.tried = 0;
        self.last_update =
            mob.game_time() + i64::from(mob.level_random().next_int_bounded(HOME_JITTER));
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
                if mob
                    .poi_type(&GlobalPos {
                        dimension: mob.dimension(),
                        pos: target,
                    })
                    .is_some()
                {
                    mob.memories_mut()
                        .set(WALK_TARGET, walk_to(target, self.speed, 1));
                    mob.note_poi_update(target);
                }
            }
            _ if self.tried < HOME_BATCH => {
                let last_update = self.last_update;
                self.cache.retain(|_, until| *until >= last_update);
            }
            _ => {}
        }
        true
    }
}

pub struct InsideBrownianWalk {
    speed: f32,
}

impl InsideBrownianWalk {
    pub fn new(speed: f32) -> InsideBrownianWalk {
        InsideBrownianWalk { speed }
    }
}

const WALK_ABSENT: [(MemoryKind, MemoryStatus); 1] =
    [(MemoryKind::WalkTarget, MemoryStatus::ValueAbsent)];

fn cube_around([x, y, z]: [i32; 3]) -> Vec<[i32; 3]> {
    (-1..=1)
        .flat_map(|dz| {
            (-1..=1).flat_map(move |dy| (-1..=1).map(move |dx| [x + dx, y + dy, z + dz]))
        })
        .collect()
}

impl<C: RestView> Trigger<C> for InsideBrownianWalk {
    fn conditions(&self) -> &Conditions {
        &WALK_ABSENT
    }

    fn run(&mut self, mob: &mut C, _time: i64) -> bool {
        let block = mob.block_position();
        if mob.sky_visible(block) {
            return false;
        }
        let mut blocks = cube_around(block);
        mob.shuffle_blocks(&mut blocks);
        let target = blocks
            .into_iter()
            .find(|&pos| !mob.sky_visible(pos) && mob.can_stand_on(pos) && mob.fits());
        if let Some(target) = target {
            mob.memories_mut()
                .set(WALK_TARGET, walk_to(target, self.speed, 0));
        }
        true
    }
}

pub struct JumpOnBed {
    speed: f32,
    target: Option<[i32; 3]>,
    remaining_time: i32,
    remaining_jumps: i32,
    cooldown: i32,
}

impl JumpOnBed {
    pub fn new(speed: f32) -> JumpOnBed {
        JumpOnBed {
            speed,
            target: None,
            remaining_time: 0,
            remaining_jumps: 0,
            cooldown: 0,
        }
    }

    fn on_or_over_bed<C: RestView>(mob: &C) -> bool {
        let [x, y, z] = mob.block_position();
        mob.jumpable_bed([x, y, z]) || mob.jumpable_bed([x, y - 1, z])
    }

    fn tired<C: RestView>(&self, mob: &C) -> bool {
        if JumpOnBed::on_or_over_bed(mob) {
            self.remaining_jumps <= 0
        } else {
            self.remaining_time <= 0
        }
    }
}

const JUMP_CONDITIONS: [(MemoryKind, MemoryStatus); 2] = [
    (MemoryKind::NearestBed, MemoryStatus::ValuePresent),
    (MemoryKind::WalkTarget, MemoryStatus::ValueAbsent),
];

impl<C: RestView> Task<C> for JumpOnBed {
    fn entry_condition(&self) -> &Conditions {
        &JUMP_CONDITIONS
    }

    fn check_extra_start_conditions(&mut self, mob: &mut C) -> bool {
        mob.baby() && (JumpOnBed::on_or_over_bed(mob) || mob.memories().has(MemoryKind::NearestBed))
    }

    fn start(&mut self, mob: &mut C, _time: i64) {
        let Some(bed) = mob.memories().get_copy(NEAREST_BED) else {
            return;
        };
        self.target = Some(bed);
        self.remaining_time = BED_TIME;
        self.remaining_jumps = MIN_JUMPS + mob.level_random().next_int_bounded(EXTRA_JUMPS);
        self.cooldown = 0;
        mob.memories_mut()
            .set(WALK_TARGET, walk_to(bed, self.speed, 0));
    }

    fn stop(&mut self, _mob: &mut C, _time: i64) {
        self.target = None;
        self.remaining_time = 0;
        self.remaining_jumps = 0;
        self.cooldown = 0;
    }

    fn can_still_use(&mut self, mob: &mut C, _time: i64) -> bool {
        mob.baby() && self.target.is_some_and(|bed| mob.jumpable_bed(bed)) && !self.tired(mob)
    }

    fn times_out(&self) -> bool {
        false
    }

    fn tick(&mut self, mob: &mut C, _time: i64) {
        if !JumpOnBed::on_or_over_bed(mob) {
            self.remaining_time -= 1;
        } else if self.cooldown > 0 {
            self.cooldown -= 1;
        } else if mob.jumpable_bed(mob.block_position()) {
            mob.jump();
            self.remaining_jumps -= 1;
            self.cooldown = JUMP_COOLDOWN;
        }
    }
}
