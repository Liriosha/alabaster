use calcite_random::RandomSource;

use crate::brain::behavior::{BrainView, Conditions, Task, Trigger};
use crate::brain::by_mob::{ByMob, Fixed};
use crate::brain::keys::{LOOK_TARGET, WALK_TARGET};
use crate::brain::kinds::MemoryKind;
use crate::brain::memory::{Memory, MemoryStatus, WalkTarget};
use crate::brain::view::BrainMob;
use crate::mob::{Fluid, MobView};

const NONE: [(MemoryKind, MemoryStatus); 0] = [];
const WALK_ABSENT_LOOK_PRESENT: [(MemoryKind, MemoryStatus); 2] = [
    (MemoryKind::WalkTarget, MemoryStatus::ValueAbsent),
    (MemoryKind::LookTarget, MemoryStatus::ValuePresent),
];

pub struct Swim {
    chance: f32,
    fluid: Fluid,
}

impl Swim {
    pub fn new(chance: f32) -> Swim {
        Swim {
            chance,
            fluid: Fluid::Floatable,
        }
    }

    pub fn in_fluid(chance: f32, fluid: Fluid) -> Swim {
        Swim { chance, fluid }
    }

    fn floating<C: MobView>(&self, mob: &C) -> bool {
        mob.fluid_height(self.fluid) > mob.fluid_jump_threshold() || mob.in_lava()
    }
}

impl<C: BrainMob> Task<C> for Swim {
    fn entry_condition(&self) -> &Conditions {
        &NONE
    }

    fn check_extra_start_conditions(&mut self, mob: &mut C) -> bool {
        self.floating(mob)
    }

    fn can_still_use(&mut self, mob: &mut C, _time: i64) -> bool {
        self.floating(mob)
    }

    fn tick(&mut self, mob: &mut C, _time: i64) {
        if mob.random().next_float() < self.chance {
            mob.controls().jump.jump();
        }
    }
}

pub struct CountDownCooldownTicks {
    cooldown: Memory<i32>,
    entry: [(MemoryKind, MemoryStatus); 1],
}

impl CountDownCooldownTicks {
    pub fn new(cooldown: Memory<i32>) -> CountDownCooldownTicks {
        CountDownCooldownTicks {
            cooldown,
            entry: [(cooldown.kind, MemoryStatus::ValuePresent)],
        }
    }
}

impl<C: BrainView> Task<C> for CountDownCooldownTicks {
    fn entry_condition(&self) -> &Conditions {
        &self.entry
    }

    fn times_out(&self) -> bool {
        false
    }

    fn can_still_use(&mut self, mob: &mut C, _time: i64) -> bool {
        mob.memories()
            .get_copy(self.cooldown)
            .is_some_and(|ticks| ticks > 0)
    }

    fn tick(&mut self, mob: &mut C, _time: i64) {
        let ticks = mob
            .memories()
            .get_copy(self.cooldown)
            .expect("a running countdown has ticks left");
        mob.memories_mut().set(self.cooldown, ticks - 1);
    }

    fn stop(&mut self, mob: &mut C, _time: i64) {
        mob.memories_mut().erase(self.cooldown.kind);
    }
}

pub struct UpdateActivityFromSchedule;

impl<C: BrainView> Trigger<C> for UpdateActivityFromSchedule {
    fn conditions(&self) -> &Conditions {
        &NONE
    }

    fn run(&mut self, mob: &mut C, _time: i64) -> bool {
        mob.update_activity_from_schedule();
        true
    }
}

pub struct EraseMemoryIf<P> {
    predicate: P,
    entry: [(MemoryKind, MemoryStatus); 1],
}

impl<P> EraseMemoryIf<P> {
    pub fn new(predicate: P, memory: MemoryKind) -> EraseMemoryIf<P> {
        EraseMemoryIf {
            predicate,
            entry: [(memory, MemoryStatus::ValuePresent)],
        }
    }
}

impl<C: BrainView, P: ByMob<C, bool>> Trigger<C> for EraseMemoryIf<P> {
    fn conditions(&self) -> &Conditions {
        &self.entry
    }

    fn run(&mut self, mob: &mut C, _time: i64) -> bool {
        if !self.predicate.of(mob) {
            return false;
        }
        mob.memories_mut().erase(self.entry[0].0);
        true
    }
}

pub struct SetWalkTargetFromLookTarget<P, S> {
    can_set: P,
    speed: S,
    close_enough: i32,
}

impl<S> SetWalkTargetFromLookTarget<Fixed<bool>, S> {
    pub fn new(speed: S, close_enough: i32) -> SetWalkTargetFromLookTarget<Fixed<bool>, S> {
        SetWalkTargetFromLookTarget {
            can_set: Fixed(true),
            speed,
            close_enough,
        }
    }
}

impl<P, S> SetWalkTargetFromLookTarget<P, S> {
    pub fn when(can_set: P, speed: S, close_enough: i32) -> SetWalkTargetFromLookTarget<P, S> {
        SetWalkTargetFromLookTarget {
            can_set,
            speed,
            close_enough,
        }
    }
}

impl<C: BrainView, P: ByMob<C, bool>, S: ByMob<C, f32>> Trigger<C>
    for SetWalkTargetFromLookTarget<P, S>
{
    fn conditions(&self) -> &Conditions {
        &WALK_ABSENT_LOOK_PRESENT
    }

    fn run(&mut self, mob: &mut C, _time: i64) -> bool {
        if !self.can_set.of(mob) {
            return false;
        }
        let target = mob
            .memories()
            .get_copy(LOOK_TARGET)
            .expect("the look target is present");
        let walk = WalkTarget {
            target,
            speed: self.speed.of(mob),
            close_enough: self.close_enough,
        };
        mob.memories_mut().set(WALK_TARGET, walk);
        true
    }
}

pub struct TriggerIf<P> {
    predicate: P,
}

impl<P> TriggerIf<P> {
    pub fn new(predicate: P) -> TriggerIf<P> {
        TriggerIf { predicate }
    }
}

impl<C: BrainView, P: ByMob<C, bool>> Trigger<C> for TriggerIf<P> {
    fn conditions(&self) -> &Conditions {
        &NONE
    }

    fn run(&mut self, mob: &mut C, _time: i64) -> bool {
        self.predicate.of(mob)
    }
}

pub struct Gated<P, T> {
    predicate: P,
    trigger: T,
}

impl<P, T> Gated<P, T> {
    pub fn new(predicate: P, trigger: T) -> Gated<P, T> {
        Gated { predicate, trigger }
    }
}

impl<C: BrainView, P: ByMob<C, bool>, T: Trigger<C>> Trigger<C> for Gated<P, T> {
    fn conditions(&self) -> &Conditions {
        self.trigger.conditions()
    }

    fn run(&mut self, mob: &mut C, time: i64) -> bool {
        self.predicate.of(mob) && self.trigger.run(mob, time)
    }
}

pub struct OnStart<T, F> {
    task: T,
    hook: F,
}

impl<T, F> OnStart<T, F> {
    pub fn new(task: T, hook: F) -> OnStart<T, F> {
        OnStart { task, hook }
    }
}

impl<C: ?Sized, T: Task<C>, F: Fn(&mut C)> Task<C> for OnStart<T, F> {
    fn entry_condition(&self) -> &Conditions {
        self.task.entry_condition()
    }

    fn check_extra_start_conditions(&mut self, mob: &mut C) -> bool {
        self.task.check_extra_start_conditions(mob)
    }

    fn start(&mut self, mob: &mut C, time: i64) {
        (self.hook)(mob);
        self.task.start(mob, time);
    }

    fn can_still_use(&mut self, mob: &mut C, time: i64) -> bool {
        self.task.can_still_use(mob, time)
    }

    fn times_out(&self) -> bool {
        self.task.times_out()
    }

    fn tick(&mut self, mob: &mut C, time: i64) {
        self.task.tick(mob, time);
    }

    fn stop(&mut self, mob: &mut C, time: i64) {
        self.task.stop(mob, time);
    }

    fn stop_timed_out(&mut self, mob: &mut C, time: i64, timed_out: bool) {
        self.task.stop_timed_out(mob, time, timed_out);
    }
}
