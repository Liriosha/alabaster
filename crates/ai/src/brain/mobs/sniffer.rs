use crate::brain::Activity;
use crate::brain::behavior::{BrainView, Conditions, Task};
use crate::brain::behaviors::direction_from_rotation;
use crate::brain::keys::{
    SNIFF_COOLDOWN, SNIFFER_DIGGING, SNIFFER_EXPLORED_POSITIONS, SNIFFER_HAPPY,
    SNIFFER_SNIFFING_TARGET, WALK_TARGET,
};
use crate::brain::kinds::MemoryKind;
use crate::brain::memory::{GlobalPos, MemoryStatus, PositionTracker, Positions, WalkTarget};
use crate::brain::view::{BrainMob, tracker_block};
use crate::controls::Controlled;
use crate::goals::land_random_pos;
use crate::mob::{AnimalView, MobView};

pub const IDLING: i32 = 0;
pub const FEELING_HAPPY: i32 = 1;
pub const SCENTING: i32 = 2;
pub const SNIFFING: i32 = 3;
pub const SEARCHING: i32 = 4;
pub const DIGGING: i32 = 5;
pub const RISING: i32 = 6;
pub const SNIFFING_COOLDOWN_TICKS: i64 = 9600;
pub const IDLE_SPEED: f32 = 1.0;
pub const PANIC_SPEED: f32 = 2.0;
pub const SNIFFING_SPEED: f32 = 1.25;
pub const TEMPTED_SPEED: f32 = 1.25;
pub const DIGGING_TIME: (i32, i32) = (160, 180);
pub const FINISHED_DIGGING_TIME: i32 = 40;
pub const FEELING_HAPPY_TIME: (i32, i32) = (40, 100);
pub const SCENTING_TIME: (i32, i32) = (40, 80);
pub const SNIFFING_TIME: (i32, i32) = (40, 80);
pub const SEARCHING_TIME: i32 = 600;
pub const MOVE_TIME: (i32, i32) = (500, 700);
const HEAD_REACH: f64 = 2.25;
const HEAD_LIFT: f32 = 0.2;
const DIG_ATTEMPTS: i32 = 5;
const DIG_RANGE: i32 = 10;
const DIG_RANGE_STEP: i32 = 2;
const DIG_VERTICAL: i32 = 3;
const DIG_ACCURACY: i32 = 1;
const EXPLORED_KEPT: usize = 20;
pub const SNIFF_REQUIREMENTS: [(MemoryKind, MemoryStatus); 3] = [
    (MemoryKind::IsPanicking, MemoryStatus::ValueAbsent),
    (
        MemoryKind::SnifferSniffingTarget,
        MemoryStatus::ValuePresent,
    ),
    (MemoryKind::WalkTarget, MemoryStatus::ValuePresent),
];
pub const DIG_REQUIREMENTS: [(MemoryKind, MemoryStatus); 3] = [
    (MemoryKind::IsPanicking, MemoryStatus::ValueAbsent),
    (MemoryKind::WalkTarget, MemoryStatus::ValueAbsent),
    (MemoryKind::SnifferDigging, MemoryStatus::ValuePresent),
];
pub const IDLE_REQUIREMENTS: [(MemoryKind, MemoryStatus); 1] =
    [(MemoryKind::SnifferDigging, MemoryStatus::ValueAbsent)];
const DIGGING_CONDITIONS: [(MemoryKind, MemoryStatus); 4] = [
    (MemoryKind::IsPanicking, MemoryStatus::ValueAbsent),
    (MemoryKind::WalkTarget, MemoryStatus::ValueAbsent),
    (MemoryKind::SnifferDigging, MemoryStatus::ValuePresent),
    (MemoryKind::SniffCooldown, MemoryStatus::ValueAbsent),
];
const FINISHED_CONDITIONS: [(MemoryKind, MemoryStatus); 4] = [
    (MemoryKind::IsPanicking, MemoryStatus::ValueAbsent),
    (MemoryKind::WalkTarget, MemoryStatus::ValueAbsent),
    (MemoryKind::SnifferDigging, MemoryStatus::ValuePresent),
    (MemoryKind::SniffCooldown, MemoryStatus::ValuePresent),
];
const HAPPY_CONDITIONS: [(MemoryKind, MemoryStatus); 1] =
    [(MemoryKind::SnifferHappy, MemoryStatus::ValuePresent)];
const SCENTING_CONDITIONS: [(MemoryKind, MemoryStatus); 5] = [
    (MemoryKind::IsPanicking, MemoryStatus::ValueAbsent),
    (MemoryKind::SnifferDigging, MemoryStatus::ValueAbsent),
    (MemoryKind::SnifferSniffingTarget, MemoryStatus::ValueAbsent),
    (MemoryKind::SnifferHappy, MemoryStatus::ValueAbsent),
    (MemoryKind::BreedTarget, MemoryStatus::ValueAbsent),
];
const SEARCHING_CONDITIONS: [(MemoryKind, MemoryStatus); 3] = [
    (MemoryKind::WalkTarget, MemoryStatus::ValuePresent),
    (MemoryKind::IsPanicking, MemoryStatus::ValueAbsent),
    (
        MemoryKind::SnifferSniffingTarget,
        MemoryStatus::ValuePresent,
    ),
];
const SNIFFING_CONDITIONS: [(MemoryKind, MemoryStatus); 3] = [
    (MemoryKind::WalkTarget, MemoryStatus::ValueAbsent),
    (MemoryKind::SnifferSniffingTarget, MemoryStatus::ValueAbsent),
    (MemoryKind::SniffCooldown, MemoryStatus::ValueAbsent),
];

pub trait SnifferView: BrainMob + AnimalView {
    fn sniffer_state(&self) -> i32;

    fn transition_to(&mut self, state: i32);

    fn passenger(&self) -> bool;

    fn diggable(&self, block: [i32; 3]) -> bool;

    fn within_border(&self, block: [i32; 3]) -> bool;

    fn on_pos(&self) -> [i32; 3];
}

fn tempted<C: BrainView>(mob: &C) -> bool {
    mob.memories().has(MemoryKind::TemptingPlayer)
}

fn panicking<C: BrainView>(mob: &C) -> bool {
    mob.memories().has(MemoryKind::IsPanicking)
}

pub fn can_sniff<C: SnifferView>(mob: &C) -> bool {
    !tempted(mob)
        && !panicking(mob)
        && !MobView::in_water(mob)
        && !mob.in_love()
        && mob.body().on_ground()
        && !mob.passenger()
        && !mob.leashed()
}

pub fn head_block_of([x, y, z]: [f64; 3], x_rot: f32, y_rot: f32) -> [i32; 3] {
    let [fx, _, fz] = direction_from_rotation(x_rot, y_rot);
    let head = [
        x + fx * HEAD_REACH,
        y + f64::from(HEAD_LIFT),
        z + fz * HEAD_REACH,
    ];
    head.map(|axis| axis.floor() as i32)
}

fn head_block<C: SnifferView>(mob: &C) -> [i32; 3] {
    let body = mob.body();
    head_block_of(body.position(), body.x_rot(), body.y_rot())
}

fn explored<C: SnifferView>(mob: &C, block: [i32; 3]) -> bool {
    let dimension = mob.dimension();
    mob.memories()
        .get(SNIFFER_EXPLORED_POSITIONS)
        .is_some_and(|Positions(known)| {
            known
                .iter()
                .any(|pos| pos.dimension == dimension && pos.pos == block)
        })
}

fn can_dig_at<C: SnifferView>(mob: &mut C, block: [i32; 3]) -> bool {
    mob.diggable(block)
        && !explored(mob, block)
        && mob.path_to_block(block, DIG_ACCURACY) == Some(true)
}

pub fn can_dig<C: SnifferView>(mob: &mut C) -> bool {
    let [x, y, z] = head_block(mob);
    let ready = !panicking(mob)
        && !tempted(mob)
        && !mob.baby()
        && !MobView::in_water(mob)
        && mob.body().on_ground()
        && !mob.passenger();
    ready && can_dig_at(mob, [x, y - 1, z])
}

pub fn calculate_dig_position<C: SnifferView>(mob: &mut C) -> Option<[i32; 3]> {
    for attempt in 0..DIG_ATTEMPTS {
        let Some(position) =
            land_random_pos(mob, DIG_RANGE + DIG_RANGE_STEP * attempt, DIG_VERTICAL)
        else {
            continue;
        };
        let [x, y, z] = position.map(|axis| axis.floor() as i32);
        if !mob.within_border([x, y, z]) {
            continue;
        }
        let below = [x, y - 1, z];
        if can_dig_at(mob, below) {
            return Some(below);
        }
    }
    None
}

fn store_explored_position<C: SnifferView>(mob: &mut C, block: [i32; 3]) {
    let mut known: Vec<GlobalPos> = mob
        .memories()
        .get(SNIFFER_EXPLORED_POSITIONS)
        .map_or_else(Vec::new, |Positions(known)| {
            known.iter().take(EXPLORED_KEPT).cloned().collect()
        });
    known.insert(
        0,
        GlobalPos {
            dimension: mob.dimension(),
            pos: block,
        },
    );
    mob.memories_mut()
        .set(SNIFFER_EXPLORED_POSITIONS, Positions(known));
}

pub fn reset_sniffing<C: SnifferView>(mob: &mut C) {
    mob.memories_mut().erase(MemoryKind::SnifferDigging);
    mob.memories_mut().erase(MemoryKind::SnifferSniffingTarget);
    mob.transition_to(IDLING);
}

pub fn update_activity<C: BrainView>(mob: &mut C) {
    mob.mind_mut().set_active_activity_to_first_valid(&[
        Activity::Dig,
        Activity::Sniff,
        Activity::Idle,
    ]);
}

pub fn tempted_close_enough<C: BrainMob>(mob: &C) -> f64 {
    if mob.baby() { 2.5 } else { 3.5 }
}

pub struct Digging;

impl<C: SnifferView> Task<C> for Digging {
    fn entry_condition(&self) -> &Conditions {
        &DIGGING_CONDITIONS
    }

    fn check_extra_start_conditions(&mut self, mob: &mut C) -> bool {
        can_sniff(mob)
    }

    fn can_still_use(&mut self, mob: &mut C, _time: i64) -> bool {
        mob.memories().has(MemoryKind::SnifferDigging) && can_dig(mob) && !mob.in_love()
    }

    fn start(&mut self, mob: &mut C, _time: i64) {
        mob.transition_to(DIGGING);
    }

    fn stop_timed_out(&mut self, mob: &mut C, _time: i64, timed_out: bool) {
        if timed_out {
            mob.memories_mut()
                .set_with_expiry(SNIFF_COOLDOWN, (), SNIFFING_COOLDOWN_TICKS);
        } else {
            reset_sniffing(mob);
        }
    }
}

pub struct FeelingHappy;

impl<C: SnifferView> Task<C> for FeelingHappy {
    fn entry_condition(&self) -> &Conditions {
        &HAPPY_CONDITIONS
    }

    fn can_still_use(&mut self, _mob: &mut C, _time: i64) -> bool {
        true
    }

    fn start(&mut self, mob: &mut C, _time: i64) {
        mob.transition_to(FEELING_HAPPY);
    }

    fn stop(&mut self, mob: &mut C, _time: i64) {
        mob.transition_to(IDLING);
        mob.memories_mut().erase(MemoryKind::SnifferHappy);
    }
}

pub struct FinishedDigging;

impl<C: SnifferView> Task<C> for FinishedDigging {
    fn entry_condition(&self) -> &Conditions {
        &FINISHED_CONDITIONS
    }

    fn can_still_use(&mut self, mob: &mut C, _time: i64) -> bool {
        mob.memories().has(MemoryKind::SnifferDigging)
    }

    fn start(&mut self, mob: &mut C, _time: i64) {
        mob.transition_to(RISING);
    }

    fn stop_timed_out(&mut self, mob: &mut C, _time: i64, timed_out: bool) {
        mob.transition_to(IDLING);
        if timed_out {
            let on = mob.on_pos();
            store_explored_position(mob, on);
        }
        mob.memories_mut().erase(MemoryKind::SnifferDigging);
        mob.memories_mut().set(SNIFFER_HAPPY, true);
    }
}

pub struct Scenting;

impl<C: SnifferView> Task<C> for Scenting {
    fn entry_condition(&self) -> &Conditions {
        &SCENTING_CONDITIONS
    }

    fn check_extra_start_conditions(&mut self, mob: &mut C) -> bool {
        !tempted(mob)
    }

    fn can_still_use(&mut self, _mob: &mut C, _time: i64) -> bool {
        true
    }

    fn start(&mut self, mob: &mut C, _time: i64) {
        mob.transition_to(SCENTING);
    }

    fn stop(&mut self, mob: &mut C, _time: i64) {
        mob.transition_to(IDLING);
    }
}

pub struct Searching;

impl<C: SnifferView> Task<C> for Searching {
    fn entry_condition(&self) -> &Conditions {
        &SEARCHING_CONDITIONS
    }

    fn check_extra_start_conditions(&mut self, mob: &mut C) -> bool {
        can_sniff(mob)
    }

    fn can_still_use(&mut self, mob: &mut C, _time: i64) -> bool {
        if !can_sniff(mob) {
            mob.transition_to(IDLING);
            return false;
        }
        let walk = mob
            .memories()
            .get_copy(WALK_TARGET)
            .and_then(|walk| tracker_block(mob, walk.target));
        let target = mob.memories().get_copy(SNIFFER_SNIFFING_TARGET);
        walk.is_some() && target.is_some() && walk == target
    }

    fn start(&mut self, mob: &mut C, _time: i64) {
        mob.transition_to(SEARCHING);
    }

    fn stop(&mut self, mob: &mut C, _time: i64) {
        if can_dig(mob) && can_sniff(mob) {
            mob.memories_mut().set(SNIFFER_DIGGING, true);
        }
        mob.memories_mut().erase(MemoryKind::WalkTarget);
        mob.memories_mut().erase(MemoryKind::SnifferSniffingTarget);
    }
}

pub struct Sniffing;

impl<C: SnifferView> Task<C> for Sniffing {
    fn entry_condition(&self) -> &Conditions {
        &SNIFFING_CONDITIONS
    }

    fn check_extra_start_conditions(&mut self, mob: &mut C) -> bool {
        !mob.baby() && can_sniff(mob)
    }

    fn can_still_use(&mut self, mob: &mut C, _time: i64) -> bool {
        can_sniff(mob)
    }

    fn start(&mut self, mob: &mut C, _time: i64) {
        mob.transition_to(SNIFFING);
    }

    fn stop_timed_out(&mut self, mob: &mut C, _time: i64, timed_out: bool) {
        mob.transition_to(IDLING);
        if !timed_out {
            return;
        }
        if let Some(target) = calculate_dig_position(mob) {
            mob.memories_mut().set(SNIFFER_SNIFFING_TARGET, target);
            mob.memories_mut().set(
                WALK_TARGET,
                WalkTarget {
                    target: PositionTracker::Block(target),
                    speed: SNIFFING_SPEED,
                    close_enough: 0,
                },
            );
        }
    }
}
