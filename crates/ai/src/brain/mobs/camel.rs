use crate::brain::Activity;
use crate::brain::behavior::{BrainView, Conditions, Task};
use crate::brain::behaviors::AnimalPanic;
use crate::brain::kinds::MemoryKind;
use crate::brain::memory::MemoryStatus;
use crate::brain::view::BrainMob;
use crate::controls::Controlled;

pub const PANIC_SPEED: f32 = 4.0;
pub const SWIM_CHANCE: f32 = 0.8;
pub const TEMPTED_SPEED: f32 = 2.5;
pub const BABY_TEMPT_CLOSE_ENOUGH: f64 = 2.5;
pub const ADULT_TEMPT_CLOSE_ENOUGH: f64 = 3.5;
pub const ADULT_FOLLOW_RANGE: (i32, i32) = (5, 16);
pub const FOLLOWING_ADULT_SPEED: f32 = 2.5;
pub const IDLE_SPEED: f32 = 2.0;
pub const SITTING_MINIMAL_POSE_SECONDS: i64 = 20;
const TICKS_PER_SECOND: i64 = 20;
pub const SITDOWN_DURATION_TICKS: i64 = 40;
pub const STANDUP_DURATION_TICKS: i64 = 52;
const NO_CONDITIONS: [(MemoryKind, MemoryStatus); 0] = [];

pub trait CamelView: BrainMob {
    fn camel_sitting(&self) -> bool;

    fn pose_time(&self) -> i64;

    fn refuses_to_move(&self) -> bool;

    fn can_change_pose(&self) -> bool;

    fn camel_mob_controlled(&self) -> bool;

    fn stand_up(&mut self);

    fn sit_down(&mut self);

    fn stand_up_instantly(&mut self);
}

pub fn willing<C: CamelView>(mob: &C) -> bool {
    !mob.refuses_to_move()
}

pub fn tempt_close_enough<C: CamelView>(mob: &C) -> f64 {
    if mob.baby() {
        BABY_TEMPT_CLOSE_ENOUGH
    } else {
        ADULT_TEMPT_CLOSE_ENOUGH
    }
}

pub fn update_activity<C: BrainView>(mob: &mut C) {
    mob.mind_mut()
        .set_active_activity_to_first_valid(&[Activity::Idle]);
}

pub fn in_pose_transition(sitting: bool, pose_time: i64) -> bool {
    pose_time
        < if sitting {
            SITDOWN_DURATION_TICKS
        } else {
            STANDUP_DURATION_TICKS
        }
}

pub fn stand_before_moving<C: CamelView>(mob: &mut C) {
    let wanted = mob.controls().movement.has_wanted();
    let settled = !in_pose_transition(mob.camel_sitting(), mob.pose_time());
    if wanted && !mob.leashed() && mob.camel_sitting() && settled && mob.can_change_pose() {
        mob.stand_up();
    }
}

pub struct CamelPanic(AnimalPanic);

impl Default for CamelPanic {
    fn default() -> CamelPanic {
        CamelPanic(AnimalPanic::new(PANIC_SPEED))
    }
}

impl<C: CamelView> Task<C> for CamelPanic {
    fn entry_condition(&self) -> &Conditions {
        Task::<C>::entry_condition(&self.0)
    }

    fn check_extra_start_conditions(&mut self, mob: &mut C) -> bool {
        self.0.check_extra_start_conditions(mob) && !mob.camel_mob_controlled()
    }

    fn start(&mut self, mob: &mut C, time: i64) {
        mob.stand_up_instantly();
        self.0.start(mob, time);
    }

    fn can_still_use(&mut self, mob: &mut C, time: i64) -> bool {
        self.0.can_still_use(mob, time)
    }

    fn times_out(&self) -> bool {
        Task::<C>::times_out(&self.0)
    }

    fn tick(&mut self, mob: &mut C, time: i64) {
        self.0.tick(mob, time);
    }

    fn stop(&mut self, mob: &mut C, time: i64) {
        self.0.stop(mob, time);
    }
}

#[derive(Default)]
pub struct RandomSitting;

impl<C: CamelView> Task<C> for RandomSitting {
    fn entry_condition(&self) -> &Conditions {
        &NO_CONDITIONS
    }

    fn check_extra_start_conditions(&mut self, mob: &mut C) -> bool {
        !mob.in_water()
            && mob.pose_time() >= SITTING_MINIMAL_POSE_SECONDS * TICKS_PER_SECOND
            && !mob.leashed()
            && mob.body().on_ground()
            && !mob.has_controlling_passenger()
            && mob.can_change_pose()
    }

    fn start(&mut self, mob: &mut C, _time: i64) {
        if mob.camel_sitting() {
            mob.stand_up();
        } else if !mob.memories().has(MemoryKind::IsPanicking) {
            mob.sit_down();
        }
    }
}
