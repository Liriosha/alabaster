use calcite_random::RandomSource;

use crate::brain::Activity;
use crate::brain::behavior::{BrainView, Conditions, Task, Trigger};
use crate::brain::behaviors::{AnimalPanic, MoveToTargetSink};
use crate::brain::kinds::MemoryKind;
use crate::brain::memory::MemoryStatus;
use crate::brain::view::{BrainMob, DamageTag};
use crate::controls::Controlled;

pub const PANIC_SPEED: f32 = 2.0;
pub const DANGER_TIME_TO_LIVE: i64 = 80;
pub const SCARE_SCAN_RATE: i32 = 5;
pub const BALL_UP_STAY_IN_STATE: i32 = 5 * 60 * 20;
const DANGER_THRESHOLD: i64 = 75;
const PEEK_EVENT_MIN: i32 = 100;
const PEEK_EVENT_MAX: i32 = 400;
const NO_CONDITIONS: [(MemoryKind, MemoryStatus); 0] = [];
const DANGER_ABSENT: [(MemoryKind, MemoryStatus); 1] = [(
    MemoryKind::DangerDetectedRecently,
    MemoryStatus::ValueAbsent,
)];
pub const PANIC_REQUIREMENTS: [(MemoryKind, MemoryStatus); 2] = [
    (
        MemoryKind::DangerDetectedRecently,
        MemoryStatus::ValuePresent,
    ),
    (MemoryKind::IsPanicking, MemoryStatus::ValueAbsent),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ArmadilloState {
    #[default]
    Idle,
    Rolling,
    Scared,
    Unrolling,
}

impl ArmadilloState {
    pub const ALL: [ArmadilloState; 4] = [
        ArmadilloState::Idle,
        ArmadilloState::Rolling,
        ArmadilloState::Scared,
        ArmadilloState::Unrolling,
    ];

    pub fn name(self) -> &'static str {
        match self {
            ArmadilloState::Idle => "idle",
            ArmadilloState::Rolling => "rolling",
            ArmadilloState::Scared => "scared",
            ArmadilloState::Unrolling => "unrolling",
        }
    }

    pub fn id(self) -> i32 {
        self as i32
    }

    pub fn by_id(id: i32) -> ArmadilloState {
        usize::try_from(id)
            .ok()
            .and_then(|index| ArmadilloState::ALL.get(index).copied())
            .unwrap_or(ArmadilloState::Idle)
    }

    pub fn named(name: &str) -> Option<ArmadilloState> {
        ArmadilloState::ALL
            .into_iter()
            .find(|state| state.name() == name)
    }

    pub fn threatened(self) -> bool {
        self != ArmadilloState::Idle
    }

    pub fn animation_duration(self) -> i64 {
        match self {
            ArmadilloState::Idle => 0,
            ArmadilloState::Rolling => 10,
            ArmadilloState::Scared => 50,
            ArmadilloState::Unrolling => 30,
        }
    }

    pub fn hides_in_shell(self, ticks_in_state: i64) -> bool {
        match self {
            ArmadilloState::Idle => false,
            ArmadilloState::Rolling => ticks_in_state > 5,
            ArmadilloState::Scared => true,
            ArmadilloState::Unrolling => ticks_in_state < 26,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArmadilloSound {
    Land,
    UnrollStart,
}

pub trait ArmadilloView: BrainMob {
    fn armadillo_state(&self) -> ArmadilloState;

    fn in_state_ticks(&self) -> i64;

    fn switch_to_state(&mut self, state: ArmadilloState);

    fn roll_up(&mut self);

    fn roll_out(&mut self);

    fn can_stay_rolled_up(&self) -> bool;

    fn play_armadillo_sound(&mut self, sound: ArmadilloSound);

    fn broadcast_peek(&mut self);
}

pub fn scared<C: ArmadilloView>(mob: &C) -> bool {
    mob.armadillo_state().threatened()
}

fn should_switch_to_scared_state<C: ArmadilloView>(mob: &C) -> bool {
    mob.armadillo_state() == ArmadilloState::Rolling
        && mob.in_state_ticks() > ArmadilloState::Rolling.animation_duration()
}

pub fn update_activity<C: BrainView>(mob: &mut C) {
    mob.mind_mut()
        .set_active_activity_to_first_valid(&[Activity::Panic, Activity::Idle]);
}

pub struct RollingOut;

impl<C: ArmadilloView> Trigger<C> for RollingOut {
    fn conditions(&self) -> &Conditions {
        &DANGER_ABSENT
    }

    fn run(&mut self, mob: &mut C, _time: i64) -> bool {
        if !scared(mob) {
            return false;
        }
        mob.roll_out();
        true
    }
}

#[derive(Default)]
pub struct ArmadilloBallUp {
    next_peek_timer: i32,
    danger_was_around: bool,
}

fn pick_next_peek_timer<C: ArmadilloView>(mob: &mut C) -> i32 {
    ArmadilloState::Scared.animation_duration() as i32
        + mob
            .random()
            .next_int_between_inclusive(PEEK_EVENT_MIN, PEEK_EVENT_MAX)
}

impl ArmadilloBallUp {
    fn watch_danger<C: ArmadilloView>(&mut self, mob: &mut C) {
        let state = mob.armadillo_state();
        let danger = mob
            .memories()
            .time_until_expiry(MemoryKind::DangerDetectedRecently);
        let around = danger > DANGER_THRESHOLD;
        if around != self.danger_was_around {
            self.next_peek_timer = pick_next_peek_timer(mob);
        }
        self.danger_was_around = around;
        let unrolling = ArmadilloState::Unrolling.animation_duration();
        if state == ArmadilloState::Scared {
            if self.next_peek_timer == 0 && mob.body().on_ground() && around {
                mob.broadcast_peek();
                self.next_peek_timer = pick_next_peek_timer(mob);
            }
            if danger < unrolling {
                mob.play_armadillo_sound(ArmadilloSound::UnrollStart);
                mob.switch_to_state(ArmadilloState::Unrolling);
            }
        } else if state == ArmadilloState::Unrolling && danger > unrolling {
            mob.switch_to_state(ArmadilloState::Scared);
        }
    }
}

impl<C: ArmadilloView> Task<C> for ArmadilloBallUp {
    fn entry_condition(&self) -> &Conditions {
        &NO_CONDITIONS
    }

    fn check_extra_start_conditions(&mut self, mob: &mut C) -> bool {
        mob.body().on_ground() && !mob.body().in_liquid_and_affected()
    }

    fn can_still_use(&mut self, mob: &mut C, _time: i64) -> bool {
        mob.armadillo_state().threatened()
    }

    fn start(&mut self, mob: &mut C, _time: i64) {
        mob.roll_up();
    }

    fn stop(&mut self, mob: &mut C, _time: i64) {
        if !mob.can_stay_rolled_up() {
            mob.roll_out();
        }
    }

    fn tick(&mut self, mob: &mut C, _time: i64) {
        if self.next_peek_timer > 0 {
            self.next_peek_timer -= 1;
        }
        if should_switch_to_scared_state(mob) {
            mob.switch_to_state(ArmadilloState::Scared);
            if mob.body().on_ground() {
                mob.play_armadillo_sound(ArmadilloSound::Land);
            }
            return;
        }
        self.watch_danger(mob);
    }
}

pub struct ArmadilloPanic(AnimalPanic);

impl Default for ArmadilloPanic {
    fn default() -> ArmadilloPanic {
        ArmadilloPanic(AnimalPanic::caused_by(
            PANIC_SPEED,
            DamageTag::PanicEnvironmentalCauses,
        ))
    }
}

impl<C: ArmadilloView> Task<C> for ArmadilloPanic {
    fn entry_condition(&self) -> &Conditions {
        Task::<C>::entry_condition(&self.0)
    }

    fn check_extra_start_conditions(&mut self, mob: &mut C) -> bool {
        self.0.check_extra_start_conditions(mob)
    }

    fn start(&mut self, mob: &mut C, time: i64) {
        mob.roll_out();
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
pub struct ArmadilloMoveToTarget(MoveToTargetSink);

impl<C: ArmadilloView> Task<C> for ArmadilloMoveToTarget {
    fn entry_condition(&self) -> &Conditions {
        Task::<C>::entry_condition(&self.0)
    }

    fn check_extra_start_conditions(&mut self, mob: &mut C) -> bool {
        !scared(mob) && self.0.check_extra_start_conditions(mob)
    }

    fn start(&mut self, mob: &mut C, time: i64) {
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
