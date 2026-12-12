use calcite_random::RandomSource;

use crate::brain::behavior::{BrainView, Conditions, Task};
use crate::brain::keys::{CANT_REACH_WALK_TARGET_SINCE, PATH, WALK_TARGET};
use crate::brain::kinds::MemoryKind;
use crate::brain::memory::{MemoryStatus, PositionTracker, WalkTarget};
use crate::brain::view::{BrainMob, tracker_block};
use crate::controls::Controlled;
use crate::goals::pos_towards;

const RETRY_COOLDOWN: i32 = 40;
const PARTIAL_HORIZONTAL: i32 = 10;
const PARTIAL_VERTICAL: i32 = 7;
const PARTIAL_SPREAD: f64 = std::f32::consts::FRAC_PI_2 as f64;
const RETARGET_DISTANCE_SQR: f64 = 4.0;
const ENTRY: [(MemoryKind, MemoryStatus); 3] = [
    (
        MemoryKind::CantReachWalkTargetSince,
        MemoryStatus::Registered,
    ),
    (MemoryKind::Path, MemoryStatus::ValueAbsent),
    (MemoryKind::WalkTarget, MemoryStatus::ValuePresent),
];

#[derive(Default)]
pub struct MoveToTargetSink {
    remaining_cooldown: i32,
    path: Option<u64>,
    last_target: Option<[i32; 3]>,
    speed: f32,
}

fn manhattan(a: [i32; 3], b: [i32; 3]) -> i32 {
    (a[0] - b[0]).abs() + (a[1] - b[1]).abs() + (a[2] - b[2]).abs()
}

fn dist_sqr(a: [i32; 3], b: [i32; 3]) -> f64 {
    let [x, y, z] = [a[0] - b[0], a[1] - b[1], a[2] - b[2]].map(f64::from);
    x * x + y * y + z * z
}

fn reached<C: BrainMob>(mob: &C, walk: &WalkTarget) -> bool {
    tracker_block(mob, walk.target)
        .is_some_and(|block| manhattan(block, mob.body().block_position()) <= walk.close_enough)
}

fn walk_spectator<C: BrainMob>(mob: &C, walk: &WalkTarget) -> bool {
    match walk.target {
        PositionTracker::Entity { id, .. } => mob.living(id).is_some_and(|living| living.spectator),
        _ => false,
    }
}

impl MoveToTargetSink {
    fn try_compute_path<C: BrainMob>(&mut self, mob: &mut C, walk: &WalkTarget, time: i64) -> bool {
        let Some(target) = tracker_block(mob, walk.target) else {
            return false;
        };
        let found = mob.path_to_block(target, 0);
        self.path = found.and_then(|_| mob.found_path_id());
        self.speed = walk.speed;
        if reached(mob, walk) {
            mob.memories_mut()
                .erase(MemoryKind::CantReachWalkTargetSince);
            return false;
        }
        if found == Some(true) {
            mob.memories_mut()
                .erase(MemoryKind::CantReachWalkTargetSince);
        } else if !mob.memories().has(MemoryKind::CantReachWalkTargetSince) {
            mob.memories_mut().set(CANT_REACH_WALK_TARGET_SINCE, time);
        }
        if self.path.is_some() {
            return true;
        }
        let bottom = [
            f64::from(target[0]) + 0.5,
            f64::from(target[1]),
            f64::from(target[2]) + 0.5,
        ];
        let Some(partial) = pos_towards(
            mob,
            PARTIAL_HORIZONTAL,
            PARTIAL_VERTICAL,
            bottom,
            PARTIAL_SPREAD,
        ) else {
            return false;
        };
        self.path = mob
            .path_to_point(partial, 0)
            .and_then(|_| mob.found_path_id());
        self.path.is_some()
    }
}

impl<C: BrainMob> Task<C> for MoveToTargetSink {
    fn entry_condition(&self) -> &Conditions {
        &ENTRY
    }

    fn check_extra_start_conditions(&mut self, mob: &mut C) -> bool {
        if self.remaining_cooldown > 0 {
            self.remaining_cooldown -= 1;
            return false;
        }
        let walk = mob
            .memories()
            .get_copy(WALK_TARGET)
            .expect("the entry condition holds a walk target");
        let reached_target = reached(mob, &walk);
        let time = BrainView::game_time(mob);
        if !reached_target && self.try_compute_path(mob, &walk, time) {
            self.last_target = tracker_block(mob, walk.target);
            return true;
        }
        mob.memories_mut().erase(MemoryKind::WalkTarget);
        if reached_target {
            mob.memories_mut()
                .erase(MemoryKind::CantReachWalkTargetSince);
        }
        false
    }

    fn can_still_use(&mut self, mob: &mut C, _time: i64) -> bool {
        if self.path.is_none() || self.last_target.is_none() {
            return false;
        }
        let Some(walk) = mob.memories().get_copy(WALK_TARGET) else {
            return false;
        };
        !mob.navigation_done() && !reached(mob, &walk) && !walk_spectator(mob, &walk)
    }

    fn stop(&mut self, mob: &mut C, _time: i64) {
        if let Some(walk) = mob.memories().get_copy(WALK_TARGET)
            && !reached(mob, &walk)
            && mob.navigation_stuck()
        {
            self.remaining_cooldown = mob.level_random().next_int_bounded(RETRY_COOLDOWN);
        }
        mob.stop_navigation();
        mob.memories_mut().erase(MemoryKind::WalkTarget);
        mob.memories_mut().erase(MemoryKind::Path);
        mob.remember_path(None);
        self.path = None;
    }

    fn start(&mut self, mob: &mut C, _time: i64) {
        mob.memories_mut().set(PATH, ());
        mob.remember_path(self.path);
        mob.follow_found_path(f64::from(self.speed));
    }

    fn tick(&mut self, mob: &mut C, time: i64) {
        let current = mob.path_id();
        if self.path != current {
            self.path = current;
            mob.memories_mut().set_or_erase(PATH, current.map(|_| ()));
            mob.remember_path(current);
        }
        let (Some(last), true) = (self.last_target, current.is_some()) else {
            return;
        };
        let walk = mob
            .memories()
            .get_copy(WALK_TARGET)
            .expect("a running walk keeps its target");
        let Some(target) = tracker_block(mob, walk.target) else {
            return;
        };
        if dist_sqr(target, last) > RETARGET_DISTANCE_SQR && self.try_compute_path(mob, &walk, time)
        {
            self.last_target = Some(target);
            self.start(mob, time);
        }
    }
}
