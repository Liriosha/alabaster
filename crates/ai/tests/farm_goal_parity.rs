use crate::support;

use std::collections::{HashMap, HashSet};

use calcite_ai::{
    BodyRotationControl, BreedGoal, Controlled, Controls, EatBlockGoal, FloatGoal,
    FollowParentGoal, Goal, Home, Hops, LookAtPlayerGoal, PanicGoal, RandomLookAroundGoal,
    RandomStrollGoal, Selectors, Sensing, TemptGoal, server_ai_step,
};
use calcite_parity::{compare_lines, run_java};
use calcite_random::{LegacyRandom, RandomSource};
use support::world::{Pig, Player, World};
use support::{CARROT, CARROT_ON_A_STICK, TestMob, angle, bits, item, offset, pitch};

const SEEDS: [i64; 4] = [5, 64, 1999, -321];
const TICKS: i32 = 2500;
const PIG: [&str; 9] = [
    "float",
    "panic",
    "breed",
    "temptStick",
    "temptFood",
    "followParent",
    "stroll",
    "lookAtPlayer",
    "lookAround",
];
const HERD: [&str; 8] = [
    "float",
    "panic",
    "breed",
    "temptFood",
    "followParent",
    "stroll",
    "lookAtPlayer",
    "lookAround",
];
const SHEEP: [&str; 9] = [
    "float",
    "panic",
    "breed",
    "temptFood",
    "followParent",
    "eatBlock",
    "stroll",
    "lookAtPlayer",
    "lookAround",
];
const BABY_AGE: i32 = -24000;

fn change(world: &mut World) {
    let script = &mut world.script;
    match script.next_int_bounded(16) {
        0 => world.panic = script.next_boolean(),
        1 => world.fire = script.next_boolean(),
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
        _ => {}
    }
    world.glimpses = world.players.iter().map(Player::glimpse).collect();
}

fn setup(seed: i64, grassy: bool) -> World {
    let mut script = LegacyRandom::new(seed);
    let mut body = TestMob::new();
    body.ground = true;
    body.only_stone = true;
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
        grassy,
        eaten: HashSet::new(),
        hops: Hops::default(),
        garden: false,
        placed: HashMap::new(),
        lava: false,
        in_lava: false,
        hunt: support::world::Hunt::default(),
        thinking: Default::default(),
    }
}

type Goals = Selectors<dyn Goal<World>>;

fn herd(goals: &mut Goals, panic: f64, tempt: f64, follow: f64) {
    let goals = &mut goals.goals;
    goals.add_goal(0, Box::new(FloatGoal::new()));
    goals.add_goal(1, Box::new(PanicGoal::new(panic)));
    goals.add_goal(2, Box::new(BreedGoal::new(1.0)));
    goals.add_goal(
        3,
        Box::new(TemptGoal::new(
            tempt,
            Box::new(|item| item == CARROT),
            false,
        )),
    );
    goals.add_goal(4, Box::new(FollowParentGoal::new(follow)));
    goals.add_goal(5, Box::new(RandomStrollGoal::water_avoiding(1.0)));
    goals.add_goal(6, Box::new(LookAtPlayerGoal::new(6.0)));
    let look_around: Box<dyn Goal<World>> = Box::new(RandomLookAroundGoal::default());
    goals.add_goal(7, look_around);
}

fn selectors(family: &str) -> (Goals, &'static [&'static str]) {
    let mut selectors: Goals = Selectors::default();
    let goals = &mut selectors.goals;
    let labels: &[&str] = match family {
        "pig" => {
            goals.add_goal(0, Box::new(FloatGoal::new()));
            goals.add_goal(1, Box::new(PanicGoal::new(1.25)));
            goals.add_goal(3, Box::new(BreedGoal::new(1.0)));
            goals.add_goal(
                4,
                Box::new(TemptGoal::new(
                    1.2,
                    Box::new(|item| item == CARROT_ON_A_STICK),
                    false,
                )),
            );
            goals.add_goal(
                4,
                Box::new(TemptGoal::new(1.2, Box::new(|item| item == CARROT), false)),
            );
            goals.add_goal(5, Box::new(FollowParentGoal::new(1.1)));
            goals.add_goal(6, Box::new(RandomStrollGoal::water_avoiding(1.0)));
            goals.add_goal(7, Box::new(LookAtPlayerGoal::new(6.0)));
            let look_around: Box<dyn Goal<World>> = Box::new(RandomLookAroundGoal::default());
            goals.add_goal(8, look_around);
            &PIG
        }
        "cow" => {
            herd(&mut selectors, 2.0, 1.25, 1.25);
            &HERD
        }
        "chicken" => {
            herd(&mut selectors, 1.4, 1.0, 1.1);
            &HERD
        }
        "sheep" => {
            goals.add_goal(0, Box::new(FloatGoal::new()));
            goals.add_goal(1, Box::new(PanicGoal::new(1.25)));
            goals.add_goal(2, Box::new(BreedGoal::new(1.0)));
            goals.add_goal(
                3,
                Box::new(TemptGoal::new(1.1, Box::new(|item| item == CARROT), false)),
            );
            goals.add_goal(4, Box::new(FollowParentGoal::new(1.1)));
            goals.add_goal(5, Box::new(EatBlockGoal::default()));
            goals.add_goal(6, Box::new(RandomStrollGoal::water_avoiding(1.0)));
            goals.add_goal(7, Box::new(LookAtPlayerGoal::new(6.0)));
            let look_around: Box<dyn Goal<World>> = Box::new(RandomLookAroundGoal::default());
            goals.add_goal(8, look_around);
            &SHEEP
        }
        _ => unreachable!("unknown family {family}"),
    };
    (selectors, labels)
}

fn ours(family: &str, seed: i64) -> Vec<String> {
    let mut world = setup(seed, family == "sheep");
    let (mut selectors, labels) = selectors(family);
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
            .map(|index| labels[index])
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

fn compare_family(family: &str) {
    let mut args = vec![family.to_owned(), TICKS.to_string()];
    args.extend(SEEDS.iter().map(i64::to_string));
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let vanilla = run_java(
        env!("CARGO_MANIFEST_DIR"),
        "tests/FarmGoalParity.java",
        &args,
        &[],
    );
    let ours: Vec<String> = SEEDS.iter().flat_map(|&seed| ours(family, seed)).collect();
    compare_lines(&vanilla, &ours);
}

#[test]
fn pig_goals_match_vanilla() {
    compare_family("pig");
}

#[test]
fn cow_goals_match_vanilla() {
    compare_family("cow");
}

#[test]
fn sheep_goals_match_vanilla() {
    compare_family("sheep");
}

#[test]
fn chicken_goals_match_vanilla() {
    compare_family("chicken");
}
