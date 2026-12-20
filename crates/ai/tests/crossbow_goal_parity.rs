use crate::support;

use std::collections::{HashMap, HashSet};

use calcite_ai::{
    BodyRotationControl, CombatView, Controlled, Controls, Goal, Hops, ItemHands,
    RandomLookAroundGoal, RangedCrossbowAttackGoal, Selectors, Sensing, server_ai_step,
};
use calcite_parity::{compare_lines, run_java};
use calcite_random::{LegacyRandom, RandomSource};
use support::crossbow::MAIN_HAND;
use support::world::{Hunt, Player, World};
use support::{TestMob, angle, bits, offset};

const SEEDS: [i64; 6] = [5, 909, -31, 4444, 18, 600];
const TICKS: i32 = 4000;

fn moved(position: [f64; 3], script: &mut LegacyRandom, spread: f64) -> [f64; 3] {
    let x = position[0] + offset(script, spread);
    [x, 0.0, position[2] + offset(script, spread)]
}

fn change(world: &mut World) {
    let script = &mut world.script;
    match script.next_int_bounded(40) {
        0..=2 => {
            let player = &mut world.players[script.next_int_bounded(2) as usize];
            player.position = moved(player.position, script, 6.0);
        }
        3 => {
            let target = if script.next_int_bounded(4) == 0 {
                None
            } else {
                Some(20 + script.next_int_bounded(2))
            };
            world.set_target(target);
        }
        4 => {
            let player = script.next_int_bounded(2) as usize;
            world.players[player].alive = script.next_int_bounded(4) != 0;
        }
        5 => {
            world.hunt.crossbow = if script.next_int_bounded(5) == 0 {
                0
            } else {
                1 + script.next_int_bounded(2)
            }
        }
        6 => {
            if script.next_int_bounded(3) == 0 {
                world.stop_using_item();
            }
        }
        7 => world.no_action_time = 0,
        _ => {}
    }
    world.glimpses = world.players.iter().map(Player::glimpse).collect();
}

fn setup(seed: i64) -> World {
    let mut script = LegacyRandom::new(seed);
    let mut body = TestMob::new();
    body.ground = true;
    body.only_stone = true;
    body.eye_height = 1.6575;
    body.movement_speed = f64::from(0.2f32);
    body.width = 0.6;
    body.height = 1.95;
    body.set_y_rot(angle(&mut script));
    body.y_head_rot = angle(&mut script);
    body.y_body_rot = angle(&mut script);
    let players = (0..2)
        .map(|index| {
            let x = offset(&mut script, 20.0);
            let z = offset(&mut script, 20.0);
            Player {
                id: 20 + index,
                position: [x, 0.0, z],
                rotation: [0.0; 2],
                spectator: false,
                alive: true,
                visibility: 1.0,
                hands: [0, 0],
                creative: false,
            }
        })
        .collect();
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
            target: Some(20),
            crossbow: MAIN_HAND,
            follow_range: Some(16.0),
            ..Hunt::default()
        },
        thinking: Default::default(),
    }
}

fn ours(seed: i64) -> Vec<String> {
    let mut world = setup(seed);
    let mut selectors: Selectors<dyn Goal<World>> = Selectors::default();
    selectors
        .goals
        .add_goal(3, Box::new(RangedCrossbowAttackGoal::new(1.0, 8.0)));
    selectors
        .goals
        .add_goal(10, Box::new(RandomLookAroundGoal::default()));
    let mut body = BodyRotationControl::default();
    let mut lines = Vec::new();
    for tick in 0..TICKS {
        change(&mut world);
        world.hunt.game_time += 1;
        world.tick_count += 1;
        world.body.old = world.body.position;
        if world.hunt.using {
            world.hunt.using_ticks += 1;
        }
        server_ai_step(&mut selectors, &mut world);
        if world.body.zza != 0.0 {
            world.body.position = moved(world.body.position, &mut world.script, 0.4);
        }
        body.tick(&mut world.body);
        let running: String = (0..selectors.goals.len())
            .map(|index| {
                if selectors.goals.is_running(index) {
                    '1'
                } else {
                    '0'
                }
            })
            .collect();
        let mob = &world.body;
        lines.push(format!(
            "{seed} {tick} {} {} {} {} {} {} {} {} {} {running} | {}",
            bits(mob.y_rot),
            bits(mob.x_rot),
            bits(mob.y_head_rot),
            bits(mob.y_body_rot),
            bits(mob.speed),
            bits(mob.zza),
            bits(mob.xxa),
            world.no_action_time,
            world.target().unwrap_or(-1),
            world.events.join(";"),
        ));
        world.events.clear();
    }
    lines
}

#[test]
fn crossbow_attack_matches_vanilla() {
    let mut args = vec![TICKS.to_string()];
    args.extend(SEEDS.iter().map(i64::to_string));
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let vanilla = run_java(
        env!("CARGO_MANIFEST_DIR"),
        "tests/CrossbowGoalParity.java",
        &args,
        &[],
    );
    let ours: Vec<String> = SEEDS.iter().flat_map(|&seed| ours(seed)).collect();
    for wanted in ["release", "shoot", "charging false", "OFF_HAND"] {
        assert!(
            ours.iter().any(|line| line.contains(wanted)),
            "nothing matched {wanted}"
        );
    }
    compare_lines(&vanilla, &ours);
}
