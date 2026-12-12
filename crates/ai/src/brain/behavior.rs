use calcite_random::{LegacyRandom, RandomSource};

use super::Activity;
use super::kinds::MemoryKind;
use super::memory::{Memories, MemoryStatus};
use super::mind::Mind;
use super::schedule::Schedule;
use crate::selector::short_type_name;

pub type Conditions = [(MemoryKind, MemoryStatus)];

pub trait BrainView {
    fn mind(&self) -> &Mind;

    fn mind_mut(&mut self) -> &mut Mind;

    fn level_random(&mut self) -> &mut LegacyRandom;

    fn game_time(&self) -> i64;

    fn scheduled_activity(&self, _schedule: Schedule) -> Activity {
        Activity::Idle
    }

    fn update_sensor_ranges(&mut self) {}

    fn take_brain_refresh(&mut self) -> bool {
        false
    }

    fn take_brain_halt(&mut self) -> bool {
        false
    }

    fn rebuild_brain(&mut self) {}

    fn memories(&self) -> &Memories {
        &self.mind().memories
    }

    fn memories_mut(&mut self) -> &mut Memories {
        &mut self.mind_mut().memories
    }

    fn update_activity_from_schedule(&mut self) {
        let time = self.game_time();
        let scheduled = self
            .mind()
            .schedule()
            .map_or(Activity::Idle, |schedule| self.scheduled_activity(schedule));
        self.mind_mut()
            .update_activity_from_schedule(time, |_| scheduled);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Stopped,
    Running,
}

pub trait Behavior<C: ?Sized> {
    fn status(&self) -> Status;

    fn required_memories(&self) -> Vec<MemoryKind>;

    fn try_start(&mut self, mob: &mut C, time: i64) -> bool;

    fn tick_or_stop(&mut self, mob: &mut C, time: i64);

    fn do_stop(&mut self, mob: &mut C, time: i64);

    fn resume(&mut self, _mob: &mut C) {}

    fn debug_string(&self) -> String {
        short_type_name(std::any::type_name::<Self>()).to_owned()
    }
}

pub trait Task<C: ?Sized> {
    fn entry_condition(&self) -> &Conditions;

    fn check_extra_start_conditions(&mut self, _mob: &mut C) -> bool {
        true
    }

    fn start(&mut self, _mob: &mut C, _time: i64) {}

    fn can_still_use(&mut self, _mob: &mut C, _time: i64) -> bool {
        false
    }

    fn times_out(&self) -> bool {
        true
    }

    fn tick(&mut self, _mob: &mut C, _time: i64) {}

    fn stop(&mut self, _mob: &mut C, _time: i64) {}

    fn resume(&mut self, _mob: &mut C) {}

    fn stop_timed_out(&mut self, mob: &mut C, time: i64, _timed_out: bool) {
        self.stop(mob, time);
    }
}

pub fn meets(memories: &Memories, conditions: &Conditions) -> bool {
    conditions
        .iter()
        .all(|&(kind, status)| memories.check(kind, status))
}

pub fn draw_duration(random: &mut impl RandomSource, min: i32, max: i32) -> i32 {
    min.wrapping_add(random.next_int_bounded(max.wrapping_add(1).wrapping_sub(min)))
}

pub struct Timed<T> {
    pub task: T,
    status: Status,
    end: i64,
    min: i32,
    max: i32,
}

impl<T> Timed<T> {
    pub const DEFAULT_DURATION: i32 = 60;

    pub fn new(task: T) -> Timed<T> {
        Timed::lasting(
            task,
            Timed::<T>::DEFAULT_DURATION,
            Timed::<T>::DEFAULT_DURATION,
        )
    }

    pub fn lasting(task: T, min: i32, max: i32) -> Timed<T> {
        Timed {
            task,
            status: Status::Stopped,
            end: 0,
            min,
            max,
        }
    }
}

impl<C: BrainView + ?Sized, T: Task<C>> Behavior<C> for Timed<T> {
    fn status(&self) -> Status {
        self.status
    }

    fn required_memories(&self) -> Vec<MemoryKind> {
        self.task
            .entry_condition()
            .iter()
            .map(|&(kind, _)| kind)
            .collect()
    }

    fn try_start(&mut self, mob: &mut C, time: i64) -> bool {
        if !meets(mob.memories(), self.task.entry_condition())
            || !self.task.check_extra_start_conditions(mob)
        {
            return false;
        }
        self.status = Status::Running;
        self.end = time + i64::from(draw_duration(mob.level_random(), self.min, self.max));
        self.task.start(mob, time);
        true
    }

    fn tick_or_stop(&mut self, mob: &mut C, time: i64) {
        let timed_out = self.task.times_out() && time > self.end;
        if !timed_out && self.task.can_still_use(mob, time) {
            self.task.tick(mob, time);
        } else {
            self.do_stop(mob, time);
        }
    }

    fn do_stop(&mut self, mob: &mut C, time: i64) {
        self.status = Status::Stopped;
        let timed_out = time > self.end;
        self.task.stop_timed_out(mob, time, timed_out);
    }

    fn resume(&mut self, mob: &mut C) {
        if self.status == Status::Running {
            self.task.resume(mob);
        }
    }

    fn debug_string(&self) -> String {
        short_type_name(std::any::type_name::<T>()).to_owned()
    }
}

pub trait Trigger<C: ?Sized> {
    fn conditions(&self) -> &Conditions;

    fn run(&mut self, mob: &mut C, time: i64) -> bool;
}

pub struct OneShot<T> {
    pub trigger: T,
    status: Status,
}

impl<T> OneShot<T> {
    pub fn new(trigger: T) -> OneShot<T> {
        OneShot {
            trigger,
            status: Status::Stopped,
        }
    }
}

impl<C: BrainView + ?Sized, T: Trigger<C>> Behavior<C> for OneShot<T> {
    fn status(&self) -> Status {
        self.status
    }

    fn required_memories(&self) -> Vec<MemoryKind> {
        self.trigger
            .conditions()
            .iter()
            .map(|&(kind, _)| kind)
            .collect()
    }

    fn try_start(&mut self, mob: &mut C, time: i64) -> bool {
        if meets(mob.memories(), self.trigger.conditions()) && self.trigger.run(mob, time) {
            self.status = Status::Running;
            return true;
        }
        false
    }

    fn tick_or_stop(&mut self, _mob: &mut C, _time: i64) {
        self.status = Status::Stopped;
    }

    fn do_stop(&mut self, _mob: &mut C, _time: i64) {
        self.status = Status::Stopped;
    }

    fn debug_string(&self) -> String {
        short_type_name(std::any::type_name::<T>()).to_owned()
    }
}

pub struct DoNothing {
    status: Status,
    end: i64,
    min: i32,
    max: i32,
}

impl DoNothing {
    pub fn new(min: i32, max: i32) -> DoNothing {
        DoNothing {
            status: Status::Stopped,
            end: 0,
            min,
            max,
        }
    }
}

impl<C: BrainView + ?Sized> Behavior<C> for DoNothing {
    fn status(&self) -> Status {
        self.status
    }

    fn required_memories(&self) -> Vec<MemoryKind> {
        Vec::new()
    }

    fn try_start(&mut self, mob: &mut C, time: i64) -> bool {
        self.status = Status::Running;
        self.end = time + i64::from(draw_duration(mob.level_random(), self.min, self.max));
        true
    }

    fn tick_or_stop(&mut self, _mob: &mut C, time: i64) {
        if time > self.end {
            self.status = Status::Stopped;
        }
    }

    fn do_stop(&mut self, _mob: &mut C, _time: i64) {
        self.status = Status::Stopped;
    }
}
