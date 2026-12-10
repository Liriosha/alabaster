use crate::support;

use std::collections::{HashMap, HashSet};

use calcite_ai::{
    BodyRotationControl, CaravanView, Controlled, Controls, Goal, Hops, LlamaFollowCaravanGoal,
    RandomLookAroundGoal, RandomStrollGoal, Selectors, Sensing, server_ai_step,
};
use calcite_parity::{compare_lines, run_java};
use calcite_random::{LegacyRandom, RandomSource};
use support::caravan::{LLAMA_SIZE, Llama};
use support::world::{Hunt, Player, World};
use support::{TestMob, angle, bits, offset};

const SEEDS: [i64; 4] = [31, 909, 4242, -6006];
const TICKS: i32 = 3000;
const GOALS: [&str; 3] = ["caravan", "stroll", "lookAround"];
const OTHERS: i32 = 5;

fn shift(position: [f64; 3], script: &mut LegacyRandom, spread: f64) -> [f64; 3] {
    let [x, _, z] = position;
    let x = x + offset(script, spread);
    let z = z + offset(script, spread);
    [x, 0.0, z]
}

fn change(world: &mut World) {
    let own = world.id;
    let script = &mut world.script;
    let herd = &mut world.hunt.herd;
    match script.next_int_bounded(16) {
        0 | 1 => {
            let llama = &mut herd.llamas[script.next_int_bounded(OTHERS) as usize];
            llama.position = shift(llama.position, script, 8.0);
        }
        2 => {
            let llama = &mut herd.llamas[script.next_int_bounded(OTHERS) as usize];
            llama.leashed = script.next_int_bounded(3) == 0;
        }
        3 => {
            let index = script.next_int_bounded(OTHERS) as usize;
            let head = script.next_int_bounded(OTHERS + 1);
            herd.leave(own, index);
            let joined = if head == OTHERS {
                own
            } else {
                herd.llamas[head as usize].id
            };
            if joined != herd.llamas[index].id {
                herd.join(own, index, joined);
            }
        }
        4 => {
            let index = script.next_int_bounded(OTHERS) as usize;
            herd.leave(own, index);
        }
        5 => {
            let llama = &mut herd.llamas[script.next_int_bounded(OTHERS) as usize];
            llama.alive = script.next_int_bounded(6) != 0;
        }
        6 => world.hunt.den.leashed = script.next_int_bounded(5) == 0,
        7 => herd.fenced = script.next_boolean(),
        8 => {
            let llama = &mut herd.llamas[script.next_int_bounded(OTHERS) as usize];
            llama.position = shift(llama.position, script, 60.0);
        }
        _ => {}
    }
}

fn id(head: Option<i32>, tail: Option<i32>) -> String {
    let marker = if tail.is_some() { "t" } else { "" };
    format!("{}{marker}", head.unwrap_or(-1))
}

fn setup(seed: i64) -> World {
    let mut script = LegacyRandom::new(seed);
    let mut body = TestMob::new();
    body.ground = true;
    body.only_stone = true;
    body.movement_speed = f64::from(0.2f32);
    body.eye_height = 1.7765;
    body.width = LLAMA_SIZE[0];
    body.height = LLAMA_SIZE[1];
    body.set_y_rot(angle(&mut script));
    body.y_head_rot = angle(&mut script);
    body.y_body_rot = angle(&mut script);
    let llamas = (0..OTHERS)
        .map(|index| {
            let x = offset(&mut script, 20.0);
            let z = offset(&mut script, 20.0);
            Llama::new(30 + index, [x, 0.0, z])
        })
        .collect();
    let players: Vec<Player> = Vec::new();
    World {
        id: 7,
        tick_count: 0,
        no_action_time: 0,
        body,
        controls: Controls::default(),
        sensing: Sensing::default(),
        random: LegacyRandom::new(seed + 1),
        script,
        players,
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
            herd: support::caravan::Herd {
                llamas,
                ..Default::default()
            },
            ..Hunt::default()
        },
        thinking: Default::default(),
    }
}

fn selectors() -> Selectors<dyn Goal<World>> {
    let mut selectors: Selectors<dyn Goal<World>> = Selectors::default();
    let goals = &mut selectors.goals;
    goals.add_goal(2, Box::new(LlamaFollowCaravanGoal::new(f64::from(2.1f32))));
    goals.add_goal(7, Box::new(RandomStrollGoal::water_avoiding(0.7)));
    goals.add_goal(9, Box::new(RandomLookAroundGoal::default()));
    selectors
}

fn running(selectors: &Selectors<dyn Goal<World>>) -> Vec<&'static str> {
    (0..selectors.goals.len())
        .filter(|&index| selectors.goals.is_running(index))
        .map(|index| GOALS[index])
        .collect()
}

fn ours(seed: i64) -> Vec<String> {
    let mut world = setup(seed);
    let mut selectors = selectors();
    let mut body = BodyRotationControl::default();
    let mut lines = Vec::new();
    for tick in 0..TICKS {
        change(&mut world);
        world.hunt.game_time += 1;
        world.tick_count += 1;
        world.body.old = world.body.position;
        server_ai_step(&mut selectors, &mut world);
        if world.body.zza != 0.0 {
            world.body.position = shift(world.body.position, &mut world.script, 0.3);
        }
        body.tick(&mut world.body);
        let caravans: String = world
            .hunt
            .herd
            .llamas
            .iter()
            .map(|llama| format!("{},", id(llama.head, llama.tail)))
            .collect();
        let own = id(world.caravan_head(), world.hunt.herd.tail);
        let mob = &world.body;
        lines.push(format!(
            "{seed} {tick} {} {} {} {} {} {} {} {} {own} {caravans} {} | {}",
            bits(mob.y_rot),
            bits(mob.x_rot),
            bits(mob.y_head_rot),
            bits(mob.y_body_rot),
            bits(mob.speed),
            bits(mob.zza),
            bits(mob.xxa),
            mob.jumping,
            running(&selectors).join(","),
            world.events.join(";"),
        ));
        world.events.clear();
    }
    lines
}

#[test]
fn llama_caravan_matches_vanilla() {
    let mut args = vec![TICKS.to_string()];
    args.extend(SEEDS.iter().map(i64::to_string));
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let vanilla = run_java(
        env!("CARGO_MANIFEST_DIR"),
        "tests/LlamaGoalParity.java",
        &args,
        &[],
    );
    let ours: Vec<String> = SEEDS.iter().flat_map(|&seed| ours(seed)).collect();
    compare_lines(&vanilla, &ours);
}
