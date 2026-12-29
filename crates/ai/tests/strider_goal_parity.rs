use crate::support;

use std::collections::{HashMap, HashSet};

use calcite_ai::{
    BodyRotationControl, BreedGoal, Controlled, Controls, FollowParentGoal, Goal, Home, Hops,
    LookAtKinGoal, LookAtPlayerGoal, PanicGoal, RandomLookAroundGoal, RandomStrollGoal, Selectors,
    Sensing, StriderGoToLavaGoal, TemptGoal, server_ai_step,
};
use calcite_parity::{compare_lines, run_java};
use calcite_random::{LegacyRandom, RandomSource};
use support::world::{Pig, Player, World};
use support::{TestMob, bits};

const SEEDS: [i64; 4] = [5, 64, 1999, -321];
const TICKS: i32 = 2500;
const LABELS: [&str; 9] = [
    "panic",
    "breed",
    "tempt",
    "goToLava",
    "followParent",
    "stroll",
    "lookAtPlayer",
    "lookAround",
    "lookAtStrider",
];
const STICK: u32 = 1;
const WARPED_FUNGUS: u32 = 2;
const WARPED_FUNGUS_ON_A_STICK: u32 = 3;
const BABY_AGE: i32 = -24000;
const STRIDER_SPEED: f64 = 0.175;
const STROLL_INTERVAL: i32 = 60;

fn angle(script: &mut LegacyRandom) -> f32 {
    (script.next_float() - 0.5) * 720.0
}

fn offset(script: &mut LegacyRandom, spread: f64) -> f64 {
    (script.next_double() - 0.5) * spread
}

fn item(kind: i32) -> u32 {
    match kind {
        0 => 0,
        1 => WARPED_FUNGUS,
        2 => WARPED_FUNGUS_ON_A_STICK,
        _ => STICK,
    }
}

fn pitch(x_rot: f32) -> f32 {
    (x_rot % 360.0).clamp(-90.0, 90.0)
}

fn change(world: &mut World) {
    let script = &mut world.script;
    match script.next_int_bounded(16) {
        0 => world.panic = script.next_boolean(),
        1 => world.in_lava = script.next_int_bounded(3) == 0,
        2 => world.floating = script.next_int_bounded(4) == 0,
        3 => world.in_love = script.next_boolean(),
        4 => {
            let pig = &mut world.pigs[script.next_int_bounded(3) as usize];
            pig.in_love = script.next_boolean();
        }
        5 => {
            let pig = &mut world.pigs[script.next_int_bounded(3) as usize];
            pig.panicking = script.next_boolean();
        }
        6 => {
            let pig = &mut world.pigs[script.next_int_bounded(3) as usize];
            pig.alive = script.next_int_bounded(5) != 0;
        }
        7 => {
            let player = &mut world.players[script.next_int_bounded(2) as usize];
            let x = player.position[0] + offset(script, 4.0);
            let z = player.position[2] + offset(script, 4.0);
            player.position = [x, 0.0, z];
            player.rotation[0] += (script.next_float() - 0.5) * 20.0;
            player.rotation[1] = pitch(player.rotation[1] + (script.next_float() - 0.5) * 20.0);
        }
        8 => {
            let player = &mut world.players[script.next_int_bounded(2) as usize];
            player.hands = [
                item(script.next_int_bounded(4)),
                item(script.next_int_bounded(4)),
            ];
        }
        9 => {
            let player = &mut world.players[script.next_int_bounded(2) as usize];
            player.spectator = script.next_int_bounded(4) == 0;
        }
        10 => {
            let player = &mut world.players[script.next_int_bounded(2) as usize];
            player.visibility = if script.next_boolean() { 1.0 } else { 0.3 };
        }
        11 => {
            world.age = if script.next_int_bounded(3) == 0 {
                BABY_AGE
            } else {
                0
            }
        }
        12 => {
            let pig = &mut world.pigs[script.next_int_bounded(3) as usize];
            let x = pig.position[0] + offset(script, 3.0);
            let z = pig.position[2] + offset(script, 3.0);
            pig.position = [x, 0.0, z];
        }
        13 => world.no_action_time = 0,
        _ => {}
    }
    world.glimpses = world.players.iter().map(Player::glimpse).collect();
}

fn setup(seed: i64) -> World {
    let mut script = LegacyRandom::new(seed);
    let mut body = TestMob::new();
    body.ground = true;
    body.only_stone = true;
    body.movement_speed = STRIDER_SPEED;
    body.set_y_rot(angle(&mut script));
    body.y_head_rot = angle(&mut script);
    body.y_body_rot = angle(&mut script);
    let age = if script.next_int_bounded(3) == 0 {
        BABY_AGE
    } else {
        0
    };
    let home = (script.next_int_bounded(4) == 0).then(|| {
        let x = script.next_int_bounded(5) - 2;
        let z = script.next_int_bounded(5) - 2;
        Home {
            center: [x, 0, z],
            radius: 3 + script.next_int_bounded(5),
        }
    });
    let pigs = (0..3)
        .map(|index| {
            let x = offset(&mut script, 12.0);
            let z = offset(&mut script, 12.0);
            Pig {
                id: 10 + index,
                position: [x, 0.0, z],
                age: if index == 1 { -100 } else { 0 },
                in_love: false,
                alive: true,
                panicking: false,
            }
        })
        .collect();
    let players = (0..2)
        .map(|index| {
            let x = offset(&mut script, 20.0);
            let z = offset(&mut script, 20.0);
            let y_rot = angle(&mut script);
            let x_rot = pitch((script.next_float() - 0.5) * 180.0);
            Player {
                id: 20 + index,
                position: [x, 0.0, z],
                rotation: [y_rot, x_rot],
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
        pigs,
        navigating: false,
        target: [0.0; 3],
        speed: 0.0,
        events: Vec::new(),
        panic: false,
        fire: false,
        floating: false,
        in_love: false,
        age,
        home,
        grassy: false,
        eaten: HashSet::new(),
        hops: Hops::default(),
        garden: false,
        placed: HashMap::new(),
        lava: true,
        in_lava: false,
        hunt: support::world::Hunt::default(),
        thinking: Default::default(),
    }
}

type Goals = Selectors<dyn Goal<World>>;

fn selectors() -> Goals {
    let mut selectors: Goals = Selectors::default();
    let goals = &mut selectors.goals;
    goals.add_goal(1, Box::new(PanicGoal::new(1.65)));
    goals.add_goal(2, Box::new(BreedGoal::new(1.0)));
    let tempting = |item| item == WARPED_FUNGUS || item == WARPED_FUNGUS_ON_A_STICK;
    goals.add_goal(3, Box::new(TemptGoal::new(1.4, Box::new(tempting), false)));
    goals.add_goal(4, Box::new(StriderGoToLavaGoal::new(1.0)));
    goals.add_goal(5, Box::new(FollowParentGoal::new(1.0)));
    goals.add_goal(
        7,
        Box::new(RandomStrollGoal::with(1.0, STROLL_INTERVAL, true)),
    );
    goals.add_goal(8, Box::new(LookAtPlayerGoal::new(8.0)));
    let look_around: Box<dyn Goal<World>> = Box::new(RandomLookAroundGoal::default());
    goals.add_goal(8, look_around);
    goals.add_goal(9, Box::new(LookAtKinGoal::new(8.0)));
    selectors
}

fn ours(seed: i64) -> Vec<String> {
    let mut world = setup(seed);
    let mut selectors = selectors();
    let mut body = BodyRotationControl::default();
    let mut lines = Vec::new();
    for tick in 0..TICKS {
        change(&mut world);
        world.tick_count += 1;
        world.body.old = world.body.position;
        server_ai_step(&mut selectors, &mut world);
        if world.body.zza != 0.0 {
            let [x, y, z] = world.body.position;
            let x = x + offset(&mut world.script, 0.3);
            let z = z + offset(&mut world.script, 0.3);
            world.body.position = [x, y, z];
        }
        body.tick(&mut world.body);
        let running: Vec<&str> = (0..selectors.goals.len())
            .filter(|&index| selectors.goals.is_running(index))
            .map(|index| LABELS[index])
            .collect();
        let mob = &world.body;
        lines.push(format!(
            "{seed} {tick} {} {} {} {} {} {} {} {} {} {} | {}",
            bits(mob.y_rot),
            bits(mob.x_rot),
            bits(mob.y_head_rot),
            bits(mob.y_body_rot),
            bits(mob.speed),
            bits(mob.zza),
            bits(mob.xxa),
            mob.jumping,
            world.no_action_time,
            running.join(","),
            world.events.join(";"),
        ));
        world.events.clear();
    }
    lines
}

#[test]
fn strider_goals_match_vanilla() {
    let mut args = vec![TICKS.to_string()];
    args.extend(SEEDS.iter().map(i64::to_string));
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let vanilla = run_java(
        env!("CARGO_MANIFEST_DIR"),
        "tests/StriderGoalParity.java",
        &args,
        &[],
    );
    let ours: Vec<String> = SEEDS.iter().flat_map(|&seed| ours(seed)).collect();
    compare_lines(&vanilla, &ours);
}
