use calcite_ai::brain::{
    Activity, ActivityData, Behavior, Brain, BrainView, DoNothing, GateBehavior, Memory,
    MemoryKind, MemoryStatus, Mind, OneShot, OrderPolicy, RunningPolicy, Sensor, Task, Timed,
    Trigger,
};
use calcite_parity::{compare_lines, run_java};
use calcite_random::{LegacyRandom, RandomSource};

const SEEDS: [i64; 16] = [
    1, 7, 42, 1234, 99_999, -5, 31_337, 2_024, 3, 11, 64, 500, 8_191, -77, 123_456, 777,
];
const TICKS: i64 = 300;
const MEMORIES: [MemoryKind; 6] = [
    MemoryKind::PlayDeadTicks,
    MemoryKind::TemptationCooldownTicks,
    MemoryKind::GazeCooldownTicks,
    MemoryKind::RamCooldownTicks,
    MemoryKind::LongJumpCoolingDown,
    MemoryKind::ItemPickupCooldownTicks,
];
const ACTIVITIES: [Activity; 12] = [
    Activity::Core,
    Activity::Idle,
    Activity::Work,
    Activity::Play,
    Activity::Rest,
    Activity::Meet,
    Activity::Panic,
    Activity::Raid,
    Activity::PreRaid,
    Activity::Hide,
    Activity::Fight,
    Activity::Avoid,
];
const STATUSES: [MemoryStatus; 3] = [
    MemoryStatus::ValuePresent,
    MemoryStatus::ValueAbsent,
    MemoryStatus::Registered,
];

type Conditions = Vec<(MemoryKind, MemoryStatus)>;
type Boxed = Box<dyn Behavior<Harness>>;

struct Harness {
    mind: Mind,
    level_random: LegacyRandom,
    script: LegacyRandom,
    time: i64,
    lines: Vec<String>,
    names: i32,
}

impl BrainView for Harness {
    fn mind(&self) -> &Mind {
        &self.mind
    }

    fn mind_mut(&mut self) -> &mut Mind {
        &mut self.mind
    }

    fn level_random(&mut self) -> &mut LegacyRandom {
        &mut self.level_random
    }

    fn game_time(&self) -> i64 {
        self.time
    }
}

fn int(kind: MemoryKind) -> Memory<i32> {
    Memory::of(kind)
}

impl Harness {
    fn say(&mut self, name: &str, event: &str) {
        let line = format!("{} {name} {event}", self.time);
        self.lines.push(line);
    }

    fn memory(&mut self) -> MemoryKind {
        MEMORIES[self.script.next_int_bounded(MEMORIES.len() as i32) as usize]
    }

    fn conditions(&mut self) -> Conditions {
        let mut conditions: Conditions = Vec::new();
        let count = self.script.next_int_bounded(3);
        for _ in 0..count {
            let kind = self.memory();
            let status = STATUSES[self.script.next_int_bounded(3) as usize];
            match conditions.iter_mut().find(|(held, _)| *held == kind) {
                Some(entry) => entry.1 = status,
                None => conditions.push((kind, status)),
            }
        }
        conditions
    }

    fn maybe_set(&mut self, name: &str) {
        if self.script.next_int_bounded(4) == 0 {
            let kind = self.memory();
            let value = self.script.next_int_bounded(100);
            let ttl = self.script.next_int_bounded(10);
            self.say(
                name,
                &format!("sets minecraft:{} {value} {ttl}", kind.name()),
            );
            self.mind
                .memories
                .set_with_expiry(int(kind), value, i64::from(ttl));
        }
    }

    fn name(&mut self, prefix: &str) -> String {
        let name = format!("{prefix}{}", self.names);
        self.names += 1;
        name
    }

    fn scripted(&mut self) -> Timed<Scripted> {
        let entry = self.conditions();
        let min = 1 + self.script.next_int_bounded(5);
        let max = min + self.script.next_int_bounded(5);
        let name = self.name("b");
        Timed::lasting(Scripted { name, entry }, min, max)
    }

    fn members(&mut self) -> Vec<(Boxed, i32)> {
        let count = 2 + self.script.next_int_bounded(2);
        let mut members: Vec<(Boxed, i32)> = Vec::new();
        for _ in 0..count {
            let member = self.scripted();
            let weight = 1 + self.script.next_int_bounded(3);
            members.push((Box::new(member), weight));
        }
        members
    }

    fn behavior(&mut self) -> Boxed {
        let kind = self.script.next_int_bounded(10);
        if kind < 5 {
            return Box::new(self.scripted());
        }
        if kind < 7 {
            let name = self.name("o");
            let conditions = self.conditions();
            return Box::new(OneShot::new(Shot { name, conditions }));
        }
        if kind == 7 {
            let entry = self.conditions();
            let members = self.members();
            let mut gate = GateBehavior::run_one(&entry, members);
            gate.reseed(self.script.next_long());
            return Box::new(gate);
        }
        if kind == 8 {
            let entry = self.conditions();
            let mut erased = Vec::new();
            if self.script.next_boolean() {
                erased.push(self.memory());
            }
            let order = [OrderPolicy::Ordered, OrderPolicy::Shuffled]
                [self.script.next_int_bounded(2) as usize];
            let running = [RunningPolicy::RunOne, RunningPolicy::TryAll]
                [self.script.next_int_bounded(2) as usize];
            let members = self.members();
            let mut gate = GateBehavior::new(&entry, &erased, order, running, members);
            gate.reseed(self.script.next_long());
            return Box::new(gate);
        }
        let min = self.script.next_int_bounded(4);
        let max = min + self.script.next_int_bounded(4);
        Box::new(DoNothing::new(min, max))
    }

    fn report(&mut self) {
        let activity = self
            .mind
            .active_non_core_activity()
            .map_or("none", Activity::name);
        let mut line = format!("{} state {activity}", self.time);
        for kind in MEMORIES {
            if !self.mind.memories.is_registered(kind) {
                line.push_str(" unregistered");
                continue;
            }
            match self.mind.memories.get_copy(int(kind)) {
                None => line.push_str(" -"),
                Some(value) => {
                    let ttl = self.mind.memories.time_until_expiry(kind);
                    line.push_str(&format!(" {value}"));
                    if ttl != i64::MAX {
                        line.push_str(&format!("/{ttl}"));
                    }
                }
            }
        }
        self.lines.push(line);
    }
}

struct Scripted {
    name: String,
    entry: Conditions,
}

impl Task<Harness> for Scripted {
    fn entry_condition(&self) -> &[(MemoryKind, MemoryStatus)] {
        &self.entry
    }

    fn check_extra_start_conditions(&mut self, mob: &mut Harness) -> bool {
        let result = mob.script.next_int_bounded(3) != 0;
        mob.say(&self.name, &format!("extra {result}"));
        result
    }

    fn start(&mut self, mob: &mut Harness, _time: i64) {
        mob.say(&self.name, "start");
        mob.maybe_set(&self.name);
    }

    fn can_still_use(&mut self, mob: &mut Harness, _time: i64) -> bool {
        let result = mob.script.next_int_bounded(6) != 0;
        mob.say(&self.name, &format!("still {result}"));
        result
    }

    fn tick(&mut self, mob: &mut Harness, _time: i64) {
        mob.say(&self.name, "tick");
    }

    fn stop(&mut self, mob: &mut Harness, _time: i64) {
        mob.say(&self.name, "stop");
        if mob.script.next_int_bounded(4) == 0 {
            let kind = mob.memory();
            mob.say(&self.name, &format!("erases minecraft:{}", kind.name()));
            mob.mind.memories.erase(kind);
        }
    }
}

struct Shot {
    name: String,
    conditions: Conditions,
}

impl Trigger<Harness> for Shot {
    fn conditions(&self) -> &[(MemoryKind, MemoryStatus)] {
        &self.conditions
    }

    fn run(&mut self, mob: &mut Harness, _time: i64) -> bool {
        let result = mob.script.next_int_bounded(2) == 0;
        mob.say(&self.name, &format!("fires {result}"));
        if result {
            mob.maybe_set(&self.name);
        }
        result
    }
}

struct Scanner {
    name: String,
    rate: i32,
    kind: MemoryKind,
}

impl Sensor<Harness> for Scanner {
    fn scan_rate(&self) -> i32 {
        self.rate
    }

    fn requires(&self) -> Vec<MemoryKind> {
        vec![self.kind]
    }

    fn sense(&mut self, mob: &mut Harness) {
        let action = mob.script.next_int_bounded(3);
        mob.say(&self.name, &format!("senses {action}"));
        match action {
            0 => {
                let value = mob.script.next_int_bounded(100);
                mob.mind.memories.set(int(self.kind), value);
            }
            1 => {
                let value = mob.script.next_int_bounded(100);
                let ttl = mob.script.next_int_bounded(8);
                mob.mind
                    .memories
                    .set_with_expiry(int(self.kind), value, i64::from(ttl));
            }
            _ => mob.mind.memories.erase(self.kind),
        }
    }
}

fn ours(seed: i64) -> Vec<String> {
    let mut mob = Harness {
        mind: Mind::default(),
        level_random: LegacyRandom::new(seed + 2),
        script: LegacyRandom::new(seed),
        time: 0,
        lines: Vec::new(),
        names: 0,
    };
    let mut body_random = LegacyRandom::new(seed + 1);
    let mut sensors: Vec<Box<dyn Sensor<Harness>>> = Vec::new();
    let sensor_count = 1 + mob.script.next_int_bounded(3);
    for index in 0..sensor_count {
        let rate = 1 + mob.script.next_int_bounded(25);
        let kind = mob.memory();
        sensors.push(Box::new(Scanner {
            name: format!("s{index}"),
            rate,
            kind,
        }));
    }
    let (mut brain, mind) = Brain::<dyn Behavior<Harness>, dyn Sensor<Harness>>::build::<Harness>(
        sensors,
        Vec::new(),
        Vec::new(),
        &mut body_random,
    );
    mob.mind = mind;
    let activity_count = 2 + mob.script.next_int_bounded(4);
    for _ in 0..activity_count {
        let activity = ACTIVITIES[mob.script.next_int_bounded(ACTIVITIES.len() as i32) as usize];
        let requirements = if mob.script.next_int_bounded(3) == 0 {
            mob.conditions()
        } else {
            Vec::new()
        };
        let erased = if mob.script.next_int_bounded(3) == 0 {
            vec![mob.memory()]
        } else {
            Vec::new()
        };
        let count = 1 + mob.script.next_int_bounded(4);
        let mut behaviors = Vec::new();
        for _ in 0..count {
            let priority = mob.script.next_int_bounded(4);
            behaviors.push((priority, mob.behavior()));
        }
        mob.lines.push(format!("activity {}", activity.name()));
        let data = ActivityData::prioritized(activity, behaviors)
            .requiring(&requirements)
            .erasing(&erased);
        brain.add_activity::<Harness>(&mut mob.mind, data);
    }
    for tick in 0..TICKS {
        mob.time = tick;
        match mob.script.next_int_bounded(8) {
            0 => {
                let kind = mob.memory();
                let value = mob.script.next_int_bounded(100);
                mob.mind.memories.set(int(kind), value);
            }
            1 => {
                let kind = mob.memory();
                let value = mob.script.next_int_bounded(100);
                let ttl = mob.script.next_int_bounded(10);
                mob.mind
                    .memories
                    .set_with_expiry(int(kind), value, i64::from(ttl));
            }
            2 => {
                let kind = mob.memory();
                mob.mind.memories.erase(kind);
            }
            3 => {
                let activity =
                    ACTIVITIES[mob.script.next_int_bounded(ACTIVITIES.len() as i32) as usize];
                mob.mind.set_active_activity_if_possible(activity);
            }
            4 => {
                let first =
                    ACTIVITIES[mob.script.next_int_bounded(ACTIVITIES.len() as i32) as usize];
                let second =
                    ACTIVITIES[mob.script.next_int_bounded(ACTIVITIES.len() as i32) as usize];
                mob.mind
                    .set_active_activity_to_first_valid(&[first, second]);
            }
            5 if mob.script.next_int_bounded(10) == 0 => {
                mob.lines.push(format!("{tick} stopAll"));
                brain.stop_all(&mut mob);
            }
            _ => {}
        }
        brain.tick(&mut mob);
        mob.report();
    }
    mob.lines
}

#[test]
fn brain_matches_vanilla() {
    let mut args = vec![TICKS.to_string()];
    args.extend(SEEDS.iter().map(i64::to_string));
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let vanilla = run_java(
        env!("CARGO_MANIFEST_DIR"),
        "tests/BrainParity.java",
        &args,
        &[],
    );
    let mut lines = Vec::new();
    for seed in SEEDS {
        lines.push(format!("seed {seed}"));
        lines.extend(ours(seed));
    }
    compare_lines(&vanilla, &lines);
}
