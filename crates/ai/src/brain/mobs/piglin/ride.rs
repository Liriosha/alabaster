use crate::brain::behavior::{Conditions, Trigger};
use crate::brain::behaviors::Ticker;
use crate::brain::keys::RIDE_TARGET;
use crate::brain::kinds::MemoryKind;
use crate::brain::memory::MemoryStatus;
use crate::brain::view::BrainBody;

use super::{NEAREST_VISIBLE_BABY_HOGLIN, PiglinView, sample};

pub const RIDE_START_INTERVAL: (i32, i32) = (200, 800);
pub const RIDE_DURATION: (i32, i32) = (200, 600);
pub const MOUNT_SPEED: f32 = 0.8;
pub const RIDE_LOOK_DISTANCE: f32 = 8.0;
pub const MAX_WALK_DISTANCE_TO_RIDE_TARGET: i32 = 8;
pub const RIDE_REQUIREMENTS: [(MemoryKind, MemoryStatus); 1] =
    [(MemoryKind::RideTarget, MemoryStatus::ValuePresent)];
pub const RIDE_ERASED: [MemoryKind; 1] = [MemoryKind::RideTarget];
const COPY_CONDITIONS: [(MemoryKind, MemoryStatus); 2] = [
    (
        MemoryKind::NearestVisibleBabyHoglin,
        MemoryStatus::ValuePresent,
    ),
    (MemoryKind::RideTarget, MemoryStatus::ValueAbsent),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ridden {
    pub baby: bool,
    pub alive: bool,
    pub hurt_recently: bool,
    pub piglin: bool,
    pub hoglin: bool,
    pub riding: bool,
}

pub struct BabySometimesRideBabyHoglin {
    ticker: Ticker,
}

impl Default for BabySometimesRideBabyHoglin {
    fn default() -> BabySometimesRideBabyHoglin {
        BabySometimesRideBabyHoglin {
            ticker: Ticker::new(RIDE_START_INTERVAL.0, RIDE_START_INTERVAL.1),
        }
    }
}

impl<C: PiglinView> Trigger<C> for BabySometimesRideBabyHoglin {
    fn conditions(&self) -> &Conditions {
        &COPY_CONDITIONS
    }

    fn run(&mut self, mob: &mut C, _time: i64) -> bool {
        if !BrainBody::baby(mob) || !self.ticker.tick_down_and_check(mob.level_random()) {
            return false;
        }
        let hoglin = mob
            .memories()
            .get_copy(NEAREST_VISIBLE_BABY_HOGLIN)
            .expect("the baby hoglin memory is present");
        let duration = sample(mob.level_random(), RIDE_DURATION);
        mob.memories_mut()
            .set_with_expiry(RIDE_TARGET, hoglin, i64::from(duration));
        true
    }
}

pub fn wants_to_stop_riding<C: PiglinView>(mob: &C, vehicle: i32) -> bool {
    let Some(ridden) = mob.ridden(vehicle) else {
        return false;
    };
    !ridden.baby
        || !ridden.alive
        || mob.memories().has(MemoryKind::HurtBy)
        || ridden.hurt_recently
        || ridden.piglin && !ridden.riding
}

pub fn is_baby_riding_baby<C: PiglinView>(mob: &C) -> bool {
    BrainBody::baby(mob)
        && mob
            .vehicle()
            .and_then(|vehicle| mob.ridden(vehicle))
            .is_some_and(|ridden| (ridden.piglin || ridden.hoglin) && ridden.baby)
}
