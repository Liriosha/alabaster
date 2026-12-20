use calcite_ai::{Flag, Flags, Goal, GoalSelector};
use calcite_parity::{compare_lines, run_java};
use calcite_random::{LegacyRandom, RandomSource};

const SEEDS: [i64; 6] = [1, 7, 42, 1234, 99_999, -5];
const TICKS: i32 = 400;
const FLAG_NAMES: [&str; 4] = ["MOVE", "LOOK", "JUMP", "TARGET"];

struct Script {
    random: LegacyRandom,
    tick: i32,
    lines: Vec<String>,
}

struct Scripted {
    name: String,
    flags: Flags,
    interruptable: bool,
    every_tick: bool,
}

impl Scripted {
    fn say(&self, script: &mut Script, event: &str) {
        let line = format!("{} {} {event}", script.tick, self.name);
        script.lines.push(line);
    }
}

impl Goal<Script> for Scripted {
    fn flags(&self) -> Flags {
        self.flags
    }

    fn can_use(&mut self, script: &mut Script) -> bool {
        let result = script.random.next_int_bounded(4) == 0;
        self.say(script, &format!("canUse {result}"));
        result
    }

    fn can_continue_to_use(&mut self, script: &mut Script) -> bool {
        let result = script.random.next_int_bounded(5) != 0;
        self.say(script, &format!("canContinueToUse {result}"));
        result
    }

    fn is_interruptable(&self) -> bool {
        self.interruptable
    }

    fn requires_update_every_tick(&self) -> bool {
        self.every_tick
    }

    fn start(&mut self, script: &mut Script) {
        self.say(script, "start");
    }

    fn stop(&mut self, script: &mut Script) {
        self.say(script, "stop");
    }

    fn tick(&mut self, script: &mut Script) {
        self.say(script, "tick");
    }
}

fn flag_list(flags: Flags) -> String {
    let names: Vec<&str> = flags.iter().map(|flag| FLAG_NAMES[flag as usize]).collect();
    format!("[{}]", names.join(", "))
}

fn ours(seed: i64) -> Vec<String> {
    let mut script = Script {
        random: LegacyRandom::new(seed),
        tick: 0,
        lines: Vec::new(),
    };
    let mut selector: GoalSelector<dyn Goal<Script>> = GoalSelector::default();
    let goals = 3 + script.random.next_int_bounded(6);
    for index in 0..goals {
        let mut flags = Flags::NONE;
        for flag in Flag::ALL {
            if script.random.next_int_bounded(3) == 0 {
                flags = flags.with(flag, true);
            }
        }
        let priority = script.random.next_int_bounded(5);
        let interruptable = script.random.next_int_bounded(4) != 0;
        let every_tick = script.random.next_int_bounded(3) == 0;
        script.lines.push(format!(
            "goal {index} priority {priority} flags {} interruptable {interruptable} everyTick {every_tick}",
            flag_list(flags)
        ));
        selector.add_goal(
            priority,
            Box::new(Scripted {
                name: format!("g{index}"),
                flags,
                interruptable,
                every_tick,
            }),
        );
    }
    for tick in 0..TICKS {
        script.tick = tick;
        if script.random.next_int_bounded(25) == 0 {
            let flag = Flag::ALL[script.random.next_int_bounded(4) as usize];
            let enabled = script.random.next_boolean();
            script.lines.push(format!(
                "{tick} control {} {enabled}",
                FLAG_NAMES[flag as usize]
            ));
            selector.set_control_flag(flag, enabled);
        }
        if tick % 2 == 0 {
            selector.tick(&mut script);
        } else {
            selector.tick_running_goals(&mut script, false);
        }
    }
    script.lines
}

#[test]
fn goal_selector_matches_vanilla() {
    for seed in SEEDS {
        let vanilla = run_java(
            env!("CARGO_MANIFEST_DIR"),
            "tests/GoalParity.java",
            &[&seed.to_string(), &TICKS.to_string()],
            &[],
        );
        compare_lines(&vanilla, &ours(seed));
    }
}
