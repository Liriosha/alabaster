use crate::brain::behavior::{Conditions, Task};
use crate::brain::by_mob::{ByMob, ByTargetMut};
use crate::brain::keys::{LOOK_TARGET, RAM_COOLDOWN_TICKS, RAM_TARGET, WALK_TARGET};
use crate::brain::kinds::MemoryKind;
use crate::brain::memory::{MemoryStatus, PositionTracker, WalkTarget};
use crate::brain::view::{BrainMob, visible_closest};
use crate::controls::Controlled;

use super::utils::entity_tracker;

pub const PREPARE_RAM_TIME_OUT: i32 = 160;
pub const RAM_READY_EVENT: u8 = 58;
pub const RAM_DONE_EVENT: u8 = 59;
const EDGE_OFFSET: f64 = 0.5;
const HORIZONTAL: [[i32; 2]; 4] = [[0, -1], [1, 0], [0, 1], [-1, 0]];
const ENTRY: [(MemoryKind, MemoryStatus); 4] = [
    (MemoryKind::LookTarget, MemoryStatus::Registered),
    (MemoryKind::RamCooldownTicks, MemoryStatus::ValueAbsent),
    (MemoryKind::VisibleMobs, MemoryStatus::ValuePresent),
    (MemoryKind::RamTarget, MemoryStatus::ValueAbsent),
];

pub trait RamView: BrainMob {
    fn broadcast_event(&mut self, event: u8);

    fn play_prepare_ram_sound(&mut self);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct RamCandidate {
    start: [i32; 3],
    target_block: [i32; 3],
    target: i32,
}

pub struct PrepareRamNearestTarget<F, T> {
    cooldown_on_fail: F,
    min_distance: i32,
    max_distance: i32,
    walk_speed: f32,
    ram_targeting: T,
    prepare_time: i64,
    reached_at: Option<i64>,
    candidate: Option<RamCandidate>,
}

impl<F, T> PrepareRamNearestTarget<F, T> {
    pub fn new(
        cooldown_on_fail: F,
        (min_distance, max_distance): (i32, i32),
        walk_speed: f32,
        ram_targeting: T,
        prepare_time: i32,
    ) -> PrepareRamNearestTarget<F, T> {
        PrepareRamNearestTarget {
            cooldown_on_fail,
            min_distance,
            max_distance,
            walk_speed,
            ram_targeting,
            prepare_time: i64::from(prepare_time),
            reached_at: None,
            candidate: None,
        }
    }

    fn choose_ram_position<C: RamView>(&mut self, mob: &mut C, target: i32) {
        self.reached_at = None;
        let Some(target_block) = target_block(mob, target) else {
            self.candidate = None;
            return;
        };
        self.candidate = self
            .ramming_start(mob, target_block)
            .map(|start| RamCandidate {
                start,
                target_block,
                target,
            });
    }

    fn ramming_start<C: RamView>(&self, mob: &mut C, target: [i32; 3]) -> Option<[i32; 3]> {
        if !walkable(mob, target) {
            return None;
        }
        let mut possible = Vec::new();
        for [dx, dz] in HORIZONTAL {
            let mut furthest = target;
            for _ in 0..self.max_distance {
                furthest = [furthest[0] + dx, furthest[1], furthest[2] + dz];
                if !walkable(mob, furthest) {
                    furthest = [furthest[0] - dx, furthest[1], furthest[2] - dz];
                    break;
                }
            }
            if manhattan(furthest, target) >= self.min_distance {
                possible.push(furthest);
            }
        }
        let own = mob.body().block_position();
        possible.sort_by(|left, right| dist_sqr(own, *left).total_cmp(&dist_sqr(own, *right)));
        possible
            .into_iter()
            .find(|&start| mob.path_to_block(start, 0) == Some(true))
    }
}

fn target_block<C: BrainMob>(mob: &C, target: i32) -> Option<[i32; 3]> {
    mob.living(target)
        .map(|living| living.glimpse.position.map(|axis| axis.floor() as i32))
}

fn walkable<C: BrainMob>(mob: &mut C, block: [i32; 3]) -> bool {
    mob.stable_destination(block) && !mob.has_malus(block)
}

fn manhattan(a: [i32; 3], b: [i32; 3]) -> i32 {
    (a[0] - b[0]).abs() + (a[1] - b[1]).abs() + (a[2] - b[2]).abs()
}

fn dist_sqr(a: [i32; 3], b: [i32; 3]) -> f64 {
    let [x, y, z] = [a[0] - b[0], a[1] - b[1], a[2] - b[2]].map(f64::from);
    x * x + y * y + z * z
}

fn edge_of_block(start: [i32; 3], target: [i32; 3]) -> [f64; 3] {
    let x_offset = EDGE_OFFSET * f64::from((target[0] - start[0]).signum());
    let z_offset = EDGE_OFFSET * f64::from((target[2] - start[2]).signum());
    [
        f64::from(target[0]) + 0.5 + x_offset,
        f64::from(target[1]),
        f64::from(target[2]) + 0.5 + z_offset,
    ]
}

impl<C: RamView, F: ByMob<C, i32>, T: ByTargetMut<C, bool>> Task<C>
    for PrepareRamNearestTarget<F, T>
{
    fn entry_condition(&self) -> &Conditions {
        &ENTRY
    }

    fn start(&mut self, mob: &mut C, _time: i64) {
        let targeting = &self.ram_targeting;
        if let Some(target) = visible_closest(mob, |mob, living| targeting.of_mut(mob, living.id()))
        {
            self.choose_ram_position(mob, target.id());
        }
    }

    fn stop(&mut self, mob: &mut C, _time: i64) {
        if !mob.memories().has(MemoryKind::RamTarget) {
            mob.broadcast_event(RAM_DONE_EVENT);
            let cooldown = self.cooldown_on_fail.of(mob);
            mob.memories_mut().set(RAM_COOLDOWN_TICKS, cooldown);
        }
    }

    fn can_still_use(&mut self, mob: &mut C, _time: i64) -> bool {
        self.candidate.is_some_and(|candidate| {
            mob.living(candidate.target)
                .is_some_and(|living| living.glimpse.alive)
        })
    }

    fn tick(&mut self, mob: &mut C, time: i64) {
        let Some(candidate) = self.candidate else {
            return;
        };
        let walk = WalkTarget {
            target: PositionTracker::Block(candidate.start),
            speed: self.walk_speed,
            close_enough: 0,
        };
        mob.memories_mut().set(WALK_TARGET, walk);
        mob.memories_mut()
            .set(LOOK_TARGET, entity_tracker(candidate.target, true));
        if target_block(mob, candidate.target) != Some(candidate.target_block) {
            mob.broadcast_event(RAM_DONE_EVENT);
            mob.stop_navigation();
            self.choose_ram_position(mob, candidate.target);
            return;
        }
        let own = mob.body().block_position();
        if own != candidate.start {
            return;
        }
        mob.broadcast_event(RAM_READY_EVENT);
        let reached = *self.reached_at.get_or_insert(time);
        if time - reached >= self.prepare_time {
            mob.memories_mut()
                .set(RAM_TARGET, edge_of_block(own, candidate.target_block));
            mob.play_prepare_ram_sound();
            self.candidate = None;
        }
    }
}
