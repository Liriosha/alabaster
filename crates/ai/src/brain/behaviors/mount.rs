use crate::brain::behavior::{BrainView, Conditions, Trigger};
use crate::brain::by_mob::ByTarget;
use crate::brain::keys::{LOOK_TARGET, RIDE_TARGET, WALK_TARGET};
use crate::brain::kinds::MemoryKind;
use crate::brain::memory::{EntityRef, MemoryStatus, WalkTarget};
use crate::mob::MobView;

use super::utils::entity_tracker;

const CLOSE_ENOUGH_TO_START_RIDING: f64 = 1.0;
const MOUNT_CLOSE_ENOUGH: i32 = 1;
const MOUNT_CONDITIONS: [(MemoryKind, MemoryStatus); 3] = [
    (MemoryKind::LookTarget, MemoryStatus::Registered),
    (MemoryKind::WalkTarget, MemoryStatus::ValueAbsent),
    (MemoryKind::RideTarget, MemoryStatus::ValuePresent),
];
const DISMOUNT_CONDITIONS: [(MemoryKind, MemoryStatus); 1] =
    [(MemoryKind::RideTarget, MemoryStatus::Registered)];

pub trait RiderView: BrainView + MobView {
    fn vehicle(&self) -> Option<i32>;

    fn start_riding(&mut self, vehicle: i32);

    fn stop_riding(&mut self);
}

fn ride_target<C: BrainView>(mob: &C) -> Option<i32> {
    mob.memories().get_copy(RIDE_TARGET).map(|EntityRef(id)| id)
}

pub struct Mount {
    speed: f32,
}

impl Mount {
    pub fn new(speed: f32) -> Mount {
        Mount { speed }
    }
}

impl<C: RiderView> Trigger<C> for Mount {
    fn conditions(&self) -> &Conditions {
        &MOUNT_CONDITIONS
    }

    fn run(&mut self, mob: &mut C, _time: i64) -> bool {
        if mob.vehicle().is_some() {
            return false;
        }
        let Some(target) = ride_target(mob).and_then(|id| mob.glimpse(id)) else {
            return false;
        };
        if mob.distance_to_sqr(target.position)
            < CLOSE_ENOUGH_TO_START_RIDING * CLOSE_ENOUGH_TO_START_RIDING
        {
            mob.start_riding(target.id);
            return true;
        }
        let walk = WalkTarget {
            target: entity_tracker(target.id, false),
            speed: self.speed,
            close_enough: MOUNT_CLOSE_ENOUGH,
        };
        mob.memories_mut()
            .set(LOOK_TARGET, entity_tracker(target.id, true));
        mob.memories_mut().set(WALK_TARGET, walk);
        true
    }
}

pub struct DismountOrSkipMounting<P> {
    max_walk_distance: i32,
    dont_ride_if: P,
}

impl<P> DismountOrSkipMounting<P> {
    pub fn new(max_walk_distance: i32, dont_ride_if: P) -> DismountOrSkipMounting<P> {
        DismountOrSkipMounting {
            max_walk_distance,
            dont_ride_if,
        }
    }
}

impl<C: RiderView, P: ByTarget<C, bool>> Trigger<C> for DismountOrSkipMounting<P> {
    fn conditions(&self) -> &Conditions {
        &DISMOUNT_CONDITIONS
    }

    fn run(&mut self, mob: &mut C, _time: i64) -> bool {
        let Some(vehicle) = mob.vehicle().or_else(|| ride_target(mob)) else {
            return false;
        };
        let max = f64::from(self.max_walk_distance);
        let valid = mob.glimpse(vehicle).is_some_and(|glimpse| {
            glimpse.alive && mob.distance_to_sqr(glimpse.position) < max * max
        });
        if valid && !self.dont_ride_if.of(mob, vehicle) {
            return false;
        }
        mob.stop_riding();
        mob.memories_mut().erase(MemoryKind::RideTarget);
        true
    }
}
