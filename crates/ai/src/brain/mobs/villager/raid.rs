use calcite_random::{LegacyRandom, RandomSource};

use crate::brain::Activity;
use crate::brain::behavior::{Conditions, Task, Trigger};
use crate::brain::keys::WALK_TARGET;
use crate::brain::kinds::MemoryKind;
use crate::brain::memory::{MemoryStatus, PositionTracker, WalkTarget};

use super::social::SocialView;

const STATUS_CHANCE: i32 = 20;
const OUTDOOR_TRIES: i32 = 10;
const OUTDOOR_SPREAD: i32 = 20;
const OUTDOOR_HALF_SPREAD: i32 = 10;
const OUTDOOR_HEIGHT: i32 = 6;
const OUTDOOR_HALF_HEIGHT: i32 = 3;
const CELEBRATE_SOUND_CHANCE: i32 = 100;
const FIREWORK_CHANCE: i32 = 200;
const DYE_COLORS: i32 = 16;
const FLIGHT_DURATIONS: i32 = 3;

const NONE: [(MemoryKind, MemoryStatus); 0] = [];
const WALK_ABSENT: [(MemoryKind, MemoryStatus); 1] =
    [(MemoryKind::WalkTarget, MemoryStatus::ValueAbsent)];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RaidGlance {
    pub id: i32,
    pub active: bool,
    pub first_wave_spawned: bool,
    pub between_waves: bool,
    pub victory: bool,
    pub loss: bool,
    pub stopped: bool,
}

pub trait RaidView: SocialView {
    fn raid_glance(&self, block: [i32; 3]) -> Option<RaidGlance>;

    fn raid_by_id(&self, id: i32) -> Option<RaidGlance>;

    fn can_see_sky(&self, block: [i32; 3]) -> bool;

    fn motion_blocking_height(&self, x: i32, z: i32) -> i32;

    fn feet_y(&self) -> f64;

    fn play_celebrate_sound(&mut self);

    fn launch_firework(&mut self, color: i32, flight_duration: i32);
}

fn has_no_blocks_above<C: RaidView>(mob: &C, target: [i32; 3]) -> bool {
    mob.can_see_sky(target)
        && f64::from(mob.motion_blocking_height(target[0], target[2])) <= mob.feet_y()
}

fn status_roll(random: &mut LegacyRandom) -> bool {
    random.next_int_bounded(STATUS_CHANCE) == 0
}

pub struct SetRaidStatus;

impl<C: RaidView> Trigger<C> for SetRaidStatus {
    fn conditions(&self) -> &Conditions {
        &NONE
    }

    fn run(&mut self, mob: &mut C, _time: i64) -> bool {
        if !status_roll(mob.level_random()) {
            return false;
        }
        if let Some(raid) = mob.raid_glance(mob.block_position()) {
            let activity = if raid.first_wave_spawned && !raid.between_waves {
                Activity::Raid
            } else {
                Activity::PreRaid
            };
            mob.mind_mut().set_default_activity(activity);
            mob.mind_mut().set_active_activity_if_possible(activity);
        }
        true
    }
}

pub struct ResetRaidStatus;

impl<C: RaidView> Trigger<C> for ResetRaidStatus {
    fn conditions(&self) -> &Conditions {
        &NONE
    }

    fn run(&mut self, mob: &mut C, _time: i64) -> bool {
        if !status_roll(mob.level_random()) {
            return false;
        }
        if mob
            .raid_glance(mob.block_position())
            .is_none_or(|raid| raid.stopped || raid.loss)
        {
            mob.mind_mut().set_default_activity(Activity::Idle);
            mob.update_activity_from_schedule();
        }
        true
    }
}

pub fn raid_victory<C: RaidView>(mob: &C) -> bool {
    mob.raid_glance(mob.block_position())
        .is_some_and(|raid| raid.victory)
}

pub fn raid_running<C: RaidView>(mob: &C) -> bool {
    mob.raid_glance(mob.block_position())
        .is_some_and(|raid| raid.active && !raid.victory && !raid.loss)
}

pub struct MoveToSkySeeingSpot {
    speed: f32,
}

impl MoveToSkySeeingSpot {
    pub fn new(speed: f32) -> MoveToSkySeeingSpot {
        MoveToSkySeeingSpot { speed }
    }
}

fn outdoor_position<C: RaidView>(mob: &mut C) -> Option<[i32; 3]> {
    let [x, y, z] = mob.block_position();
    for _ in 0..OUTDOOR_TRIES {
        let dx = mob.entity_random().next_int_bounded(OUTDOOR_SPREAD) - OUTDOOR_HALF_SPREAD;
        let dy = mob.entity_random().next_int_bounded(OUTDOOR_HEIGHT) - OUTDOOR_HALF_HEIGHT;
        let dz = mob.entity_random().next_int_bounded(OUTDOOR_SPREAD) - OUTDOOR_HALF_SPREAD;
        let candidate = [x + dx, y + dy, z + dz];
        if has_no_blocks_above(mob, candidate) {
            return Some(candidate);
        }
    }
    None
}

impl<C: RaidView> Trigger<C> for MoveToSkySeeingSpot {
    fn conditions(&self) -> &Conditions {
        &WALK_ABSENT
    }

    fn run(&mut self, mob: &mut C, _time: i64) -> bool {
        if mob.can_see_sky(mob.block_position()) {
            return false;
        }
        if let Some([x, y, z]) = outdoor_position(mob) {
            let target = PositionTracker::Block([x, y, z]);
            mob.memories_mut().set(
                WALK_TARGET,
                WalkTarget {
                    target,
                    speed: self.speed,
                    close_enough: 0,
                },
            );
        }
        true
    }
}

#[derive(Default)]
pub struct CelebrateVillagersSurvivedRaid {
    raid: Option<i32>,
}

impl<C: RaidView> Task<C> for CelebrateVillagersSurvivedRaid {
    fn entry_condition(&self) -> &Conditions {
        &NONE
    }

    fn check_extra_start_conditions(&mut self, mob: &mut C) -> bool {
        let block = mob.block_position();
        let raid = mob.raid_glance(block);
        self.raid = raid.map(|raid| raid.id);
        raid.is_some_and(|raid| raid.victory) && has_no_blocks_above(mob, block)
    }

    fn can_still_use(&mut self, mob: &mut C, _time: i64) -> bool {
        self.raid
            .and_then(|id| mob.raid_by_id(id))
            .is_some_and(|raid| !raid.stopped)
    }

    fn tick(&mut self, mob: &mut C, _time: i64) {
        if mob.entity_random().next_int_bounded(CELEBRATE_SOUND_CHANCE) == 0 {
            mob.play_celebrate_sound();
        }
        if mob.entity_random().next_int_bounded(FIREWORK_CHANCE) == 0
            && has_no_blocks_above(mob, mob.block_position())
        {
            let color = mob.entity_random().next_int_bounded(DYE_COLORS);
            let flight_duration = mob.entity_random().next_int_bounded(FLIGHT_DURATIONS);
            mob.launch_firework(color, flight_duration);
        }
    }

    fn stop(&mut self, mob: &mut C, _time: i64) {
        self.raid = None;
        mob.update_activity_from_schedule();
    }
}
