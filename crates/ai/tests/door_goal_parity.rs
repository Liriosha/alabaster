use crate::support;

use std::collections::{HashMap, HashSet};

use calcite_ai::{BreakDoorGoal, Controls, Goal, Hops, Selectors, Sensing, server_ai_step};
use calcite_parity::{compare_lines, run_java};
use calcite_random::{LegacyRandom, RandomSource};
use support::TestMob;
use support::world::{Hunt, World};

const SEEDS: [i64; 4] = [5, 61, 4242, -330];
const TICKS: i32 = 4000;
const BROKEN: &str = "levelEvent 1021";

fn around(script: &mut LegacyRandom, spread: i32) -> i32 {
    script.next_int_bounded(spread * 2 + 1) - spread
}

fn change(world: &mut World) {
    let script = &mut world.script;
    let hunt = &mut world.hunt;
    match script.next_int_bounded(40) {
        0 => hunt.collision = script.next_int_bounded(4) != 0,
        1 => {
            let x = around(script, 2);
            let z = around(script, 2);
            hunt.door = Some([x, 1, z]);
            hunt.door_open = script.next_int_bounded(5) == 0;
        }
        2 => hunt.hard = script.next_int_bounded(5) != 0,
        3 => {
            world.navigating = script.next_int_bounded(4) != 0;
            let x = around(script, 1);
            let z = around(script, 1);
            hunt.followed = Some([x, 0, z]);
            world.target = [f64::from(x), 0.0, f64::from(z)];
        }
        4 => {
            let x = 0.5 + (script.next_double() - 0.5) * 1.5;
            let z = 0.5 + (script.next_double() - 0.5) * 1.5;
            world.body.position = [x, 0.0, z];
        }
        5 => hunt.no_griefing = script.next_int_bounded(6) == 0,
        6 => hunt.swinging = script.next_boolean(),
        _ => {}
    }
}

fn setup(seed: i64) -> World {
    let mut body = TestMob::new();
    body.only_stone = true;
    body.movement_speed = 0.23;
    body.eye_height = 1.74;
    body.width = 0.6;
    World {
        id: 7,
        tick_count: 0,
        no_action_time: 0,
        body,
        controls: Controls::default(),
        sensing: Sensing::default(),
        random: LegacyRandom::new(seed + 1),
        script: LegacyRandom::new(seed),
        players: Vec::new(),
        glimpses: Vec::new(),
        pigs: Vec::new(),
        navigating: false,
        target: [0.0; 3],
        speed: 0.0,
        events: Vec::new(),
        panic: false,
        fire: false,
        floating: false,
        in_love: false,
        age: 0,
        home: None,
        grassy: false,
        eaten: HashSet::new(),
        hops: Hops::default(),
        garden: false,
        placed: HashMap::new(),
        lava: false,
        in_lava: false,
        hunt: Hunt {
            hard: true,
            ..Hunt::default()
        },
        thinking: Default::default(),
    }
}

fn ours(seed: i64) -> Vec<String> {
    let mut world = setup(seed);
    let mut selectors: Selectors<dyn Goal<World>> = Selectors::default();
    selectors.goals.add_goal(1, Box::new(BreakDoorGoal::new()));
    let mut lines = Vec::new();
    for tick in 0..TICKS {
        change(&mut world);
        world.hunt.game_time += 1;
        world.tick_count += 1;
        server_ai_step(&mut selectors, &mut world);
        lines.push(format!(
            "{seed} {tick} {} | {}",
            selectors.goals.is_running(0),
            world.events.join(";")
        ));
        world.events.clear();
    }
    lines
}

#[test]
fn door_breaking_matches_vanilla() {
    let mut args = vec![TICKS.to_string()];
    args.extend(SEEDS.iter().map(i64::to_string));
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let vanilla = run_java(
        env!("CARGO_MANIFEST_DIR"),
        "tests/DoorGoalParity.java",
        &args,
        &[],
    );
    let ours: Vec<String> = SEEDS.iter().flat_map(|&seed| ours(seed)).collect();
    let broken = ours.iter().filter(|line| line.contains(BROKEN)).count();
    assert!(broken > 0, "no door was broken");
    compare_lines(&vanilla, &ours);
}
