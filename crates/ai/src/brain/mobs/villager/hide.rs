use crate::brain::behavior::{Conditions, Trigger};
use crate::brain::keys::{HEARD_BELL_TIME, HIDING_PLACE, HOME, WALK_TARGET};
use crate::brain::kinds::MemoryKind;
use crate::brain::memory::{GlobalPos, MemoryStatus, PositionTracker, WalkTarget};

use super::poi::closer_to_center_than;
use super::view::VillagerView;

const HIDE_TIMEOUT: i64 = 300;
const TICKS_PER_SECOND: i32 = 20;

const HIDDEN_CONDITIONS: [(MemoryKind, MemoryStatus); 2] = [
    (MemoryKind::HidingPlace, MemoryStatus::ValuePresent),
    (MemoryKind::HeardBellTime, MemoryStatus::ValuePresent),
];
const LOCATE_CONDITIONS: [(MemoryKind, MemoryStatus); 7] = [
    (MemoryKind::WalkTarget, MemoryStatus::ValueAbsent),
    (MemoryKind::Home, MemoryStatus::Registered),
    (MemoryKind::HidingPlace, MemoryStatus::Registered),
    (MemoryKind::Path, MemoryStatus::Registered),
    (MemoryKind::LookTarget, MemoryStatus::Registered),
    (MemoryKind::BreedTarget, MemoryStatus::Registered),
    (MemoryKind::InteractionTarget, MemoryStatus::Registered),
];
const LOCATE_ERASED: [MemoryKind; 4] = [
    MemoryKind::Path,
    MemoryKind::LookTarget,
    MemoryKind::BreedTarget,
    MemoryKind::InteractionTarget,
];

pub trait HideView: VillagerView {
    fn first_home_within(&mut self, radius: i32) -> Option<[i32; 3]>;

    fn random_home_within(&mut self, radius: i32) -> Option<[i32; 3]>;
}

pub struct SetHiddenState {
    stay_hidden: i32,
    close_enough: f64,
    ticks_hidden: i32,
}

impl SetHiddenState {
    pub fn new(seconds: i32, close_enough: i32) -> SetHiddenState {
        SetHiddenState {
            stay_hidden: seconds * TICKS_PER_SECOND,
            close_enough: f64::from(close_enough),
            ticks_hidden: 0,
        }
    }
}

fn within(a: [i32; 3], b: [i32; 3], distance: f64) -> bool {
    let sqr: f64 = (0..3)
        .map(|axis| f64::from(a[axis] - b[axis]).powi(2))
        .sum();
    sqr < distance * distance
}

impl<C: VillagerView> Trigger<C> for SetHiddenState {
    fn conditions(&self) -> &Conditions {
        &HIDDEN_CONDITIONS
    }

    fn run(&mut self, mob: &mut C, time: i64) -> bool {
        let heard = mob
            .memories()
            .get_copy(HEARD_BELL_TIME)
            .expect("the conditions hold a bell time");
        if self.ticks_hidden <= self.stay_hidden && heard + HIDE_TIMEOUT > time {
            let hiding = mob
                .memories()
                .get(HIDING_PLACE)
                .map(|place| place.pos)
                .expect("the conditions hold a hiding place");
            if within(hiding, mob.block_position(), self.close_enough) {
                self.ticks_hidden += 1;
            }
            return true;
        }
        mob.memories_mut().erase(MemoryKind::HeardBellTime);
        mob.memories_mut().erase(MemoryKind::HidingPlace);
        mob.update_activity_from_schedule();
        self.ticks_hidden = 0;
        true
    }
}

pub struct LocateHidingPlace {
    radius: i32,
    speed: f32,
    close_enough: i32,
}

impl LocateHidingPlace {
    pub fn new(radius: i32, speed: f32, close_enough: i32) -> LocateHidingPlace {
        LocateHidingPlace {
            radius,
            speed,
            close_enough,
        }
    }
}

impl<C: HideView> Trigger<C> for LocateHidingPlace {
    fn conditions(&self) -> &Conditions {
        &LOCATE_CONDITIONS
    }

    fn run(&mut self, mob: &mut C, _time: i64) -> bool {
        let close_enough = f64::from(self.close_enough);
        let found = mob
            .first_home_within(self.close_enough + 1)
            .filter(|&pos| closer_to_center_than(pos, mob.position(), close_enough))
            .or_else(|| mob.random_home_within(self.radius))
            .or_else(|| mob.memories().get(HOME).map(|home| home.pos));
        let Some(pos) = found else {
            return true;
        };
        for kind in LOCATE_ERASED {
            mob.memories_mut().erase(kind);
        }
        let dimension = mob.dimension();
        mob.memories_mut()
            .set(HIDING_PLACE, GlobalPos { dimension, pos });
        if !closer_to_center_than(pos, mob.position(), close_enough) {
            mob.memories_mut().set(
                WALK_TARGET,
                WalkTarget {
                    target: PositionTracker::Block(pos),
                    speed: self.speed,
                    close_enough: self.close_enough,
                },
            );
        }
        true
    }
}
