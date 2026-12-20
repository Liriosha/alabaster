use calcite_java::{hash_map_order, string_hash};
use calcite_random::{LegacyRandom, RandomSource, shuffle_seed};

use super::behavior::{Behavior, BrainView, Conditions, Status, Trigger, meets};
use super::kinds::MemoryKind;
use super::memory::MemoryStatus;

pub struct ShufflingList<T> {
    entries: Vec<(T, i32, f64)>,
    random: LegacyRandom,
}

impl<T> ShufflingList<T> {
    pub fn new() -> ShufflingList<T> {
        ShufflingList::seeded(shuffle_seed())
    }

    pub fn seeded(seed: i64) -> ShufflingList<T> {
        ShufflingList {
            entries: Vec::new(),
            random: LegacyRandom::new(seed),
        }
    }

    pub fn add(&mut self, data: T, weight: i32) {
        self.entries.push((data, weight, 0.0));
    }

    pub fn shuffle(&mut self) {
        for entry in &mut self.entries {
            let draw = f64::from(self.random.next_float());
            let exponent = f64::from(1.0f32 / entry.1 as f32);
            entry.2 = -calcite_math::pow(draw, exponent);
        }
        self.entries
            .sort_by(|left, right| left.2.total_cmp(&right.2));
    }

    pub fn iter(&self) -> impl Iterator<Item = &T> {
        self.entries.iter().map(|entry| &entry.0)
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut T> {
        self.entries.iter_mut().map(|entry| &mut entry.0)
    }
}

impl<T> Default for ShufflingList<T> {
    fn default() -> ShufflingList<T> {
        ShufflingList::new()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrderPolicy {
    Ordered,
    Shuffled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunningPolicy {
    RunOne,
    TryAll,
}

pub struct GateBehavior<B: ?Sized> {
    entry: Vec<(MemoryKind, MemoryStatus)>,
    erased_on_exit: Vec<MemoryKind>,
    order: OrderPolicy,
    running: RunningPolicy,
    behaviors: ShufflingList<Box<B>>,
    status: Status,
}

impl<B: ?Sized> GateBehavior<B> {
    pub fn new(
        entry: &Conditions,
        erased_on_exit: &[MemoryKind],
        order: OrderPolicy,
        running: RunningPolicy,
        behaviors: Vec<(Box<B>, i32)>,
    ) -> GateBehavior<B> {
        let mut list = ShufflingList::new();
        for (behavior, weight) in behaviors {
            list.add(behavior, weight);
        }
        GateBehavior {
            entry: entry.to_vec(),
            erased_on_exit: erased_on_exit.to_vec(),
            order,
            running,
            behaviors: list,
            status: Status::Stopped,
        }
    }

    pub fn run_one(entry: &Conditions, behaviors: Vec<(Box<B>, i32)>) -> GateBehavior<B> {
        GateBehavior::new(
            entry,
            &[],
            OrderPolicy::Shuffled,
            RunningPolicy::RunOne,
            behaviors,
        )
    }

    pub fn reseed(&mut self, seed: i64) {
        self.behaviors.random = LegacyRandom::new(seed);
    }
}

impl<C: BrainView + ?Sized, B: Behavior<C> + ?Sized> Behavior<C> for GateBehavior<B> {
    fn status(&self) -> Status {
        self.status
    }

    fn required_memories(&self) -> Vec<MemoryKind> {
        let mut memories: Vec<MemoryKind> = self.entry.iter().map(|&(kind, _)| kind).collect();
        for behavior in self.behaviors.iter() {
            memories.extend(behavior.required_memories());
        }
        memories
    }

    fn try_start(&mut self, mob: &mut C, time: i64) -> bool {
        if !meets(mob.memories(), &self.entry) {
            return false;
        }
        self.status = Status::Running;
        if self.order == OrderPolicy::Shuffled {
            self.behaviors.shuffle();
        }
        for behavior in self.behaviors.iter_mut() {
            if behavior.status() == Status::Stopped
                && behavior.try_start(mob, time)
                && self.running == RunningPolicy::RunOne
            {
                break;
            }
        }
        true
    }

    fn resume(&mut self, mob: &mut C) {
        for behavior in self.behaviors.iter_mut() {
            behavior.resume(mob);
        }
    }

    fn tick_or_stop(&mut self, mob: &mut C, time: i64) {
        for behavior in self.behaviors.iter_mut() {
            if behavior.status() == Status::Running {
                behavior.tick_or_stop(mob, time);
            }
        }
        if self
            .behaviors
            .iter()
            .all(|behavior| behavior.status() != Status::Running)
        {
            self.do_stop(mob, time);
        }
    }

    fn do_stop(&mut self, mob: &mut C, time: i64) {
        self.status = Status::Stopped;
        for behavior in self.behaviors.iter_mut() {
            if behavior.status() == Status::Running {
                behavior.do_stop(mob, time);
            }
        }
        for &kind in &self.erased_on_exit {
            mob.memories_mut().erase(kind);
        }
    }

    fn debug_string(&self) -> String {
        let mut running: Vec<String> = Vec::new();
        for behavior in self
            .behaviors
            .iter()
            .filter(|behavior| behavior.status() == Status::Running)
        {
            let name = behavior.debug_string();
            if !running.contains(&name) {
                running.push(name);
            }
        }
        let hashes: Vec<i32> = running.iter().map(|name| string_hash(name)).collect();
        let names: Vec<&str> = hash_map_order(&hashes)
            .into_iter()
            .map(|index| running[index].as_str())
            .collect();
        let gate = if self.order == OrderPolicy::Shuffled && self.running == RunningPolicy::RunOne {
            "RunOne"
        } else {
            "GateBehavior"
        };
        format!("{gate}: [{}]", names.join(", "))
    }
}

pub struct TriggerGate<T: ?Sized> {
    order: OrderPolicy,
    running: RunningPolicy,
    triggers: ShufflingList<Box<T>>,
}

impl<T: ?Sized> TriggerGate<T> {
    pub fn new(
        order: OrderPolicy,
        running: RunningPolicy,
        triggers: Vec<(Box<T>, i32)>,
    ) -> TriggerGate<T> {
        let mut list = ShufflingList::new();
        for (trigger, weight) in triggers {
            list.add(trigger, weight);
        }
        TriggerGate {
            order,
            running,
            triggers: list,
        }
    }

    pub fn one_shuffled(triggers: Vec<(Box<T>, i32)>) -> TriggerGate<T> {
        TriggerGate::new(OrderPolicy::Shuffled, RunningPolicy::RunOne, triggers)
    }
}

impl<C: BrainView, T: Trigger<C> + ?Sized> Trigger<C> for TriggerGate<T> {
    fn conditions(&self) -> &Conditions {
        &[]
    }

    fn run(&mut self, mob: &mut C, time: i64) -> bool {
        if self.order == OrderPolicy::Shuffled {
            self.triggers.shuffle();
        }
        for trigger in self.triggers.iter_mut() {
            let fired = meets(mob.memories(), trigger.conditions()) && trigger.run(mob, time);
            if fired && self.running == RunningPolicy::RunOne {
                break;
            }
        }
        true
    }
}
