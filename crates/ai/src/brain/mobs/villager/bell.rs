use calcite_random::RandomSource;

use crate::brain::Activity;
use crate::brain::behavior::{Conditions, Trigger};
use crate::brain::keys::MEETING_POINT;
use crate::brain::kinds::MemoryKind;
use crate::brain::memory::MemoryStatus;

use super::social::SocialView;

const RING_CHANCE: f32 = 0.95;
const RING_DISTANCE: f64 = 3.0;

const MEETING: [(MemoryKind, MemoryStatus); 1] =
    [(MemoryKind::MeetingPoint, MemoryStatus::ValuePresent)];
const HEARD_BELL: [(MemoryKind, MemoryStatus); 1] =
    [(MemoryKind::HeardBellTime, MemoryStatus::ValuePresent)];

pub struct RingBell;

fn closer_than(a: [i32; 3], b: [i32; 3], distance: f64) -> bool {
    let sqr: f64 = (0..3)
        .map(|axis| f64::from(a[axis] - b[axis]).powi(2))
        .sum();
    sqr < distance * distance
}

impl<C: SocialView> Trigger<C> for RingBell {
    fn conditions(&self) -> &Conditions {
        &MEETING
    }

    fn run(&mut self, mob: &mut C, _time: i64) -> bool {
        if mob.level_random().next_float() <= RING_CHANCE {
            return false;
        }
        let pos = mob
            .memories()
            .get(MEETING_POINT)
            .map(|meeting| meeting.pos)
            .expect("the conditions hold a meeting point");
        if closer_than(pos, mob.block_position(), RING_DISTANCE) && mob.bell_at(pos) {
            mob.ring_bell(pos);
        }
        true
    }
}

pub struct ReactToBell;

impl<C: SocialView> Trigger<C> for ReactToBell {
    fn conditions(&self) -> &Conditions {
        &HEARD_BELL
    }

    fn run(&mut self, mob: &mut C, _time: i64) -> bool {
        if !mob.raid_at(mob.block_position()) {
            mob.mind_mut()
                .set_active_activity_if_possible(Activity::Hide);
        }
        true
    }
}
