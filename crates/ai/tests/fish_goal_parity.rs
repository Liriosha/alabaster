use crate::support;

use std::collections::{HashMap, HashSet};

use calcite_ai::{
    AvoidEntityGoal, BodyRotationControl, Controlled, Controls, FishSwimGoal,
    FollowFlockLeaderGoal, Goal, Hops, MoveStyle, PanicGoal, Selectors, Sensing, Threats,
    server_ai_step,
};
use calcite_parity::{compare_lines, run_java};
use calcite_random::{LegacyRandom, RandomSource};
use support::world::{Hunt, Pig, Player, World, bits64};
use support::{TestMob, angle, bits, offset};

const SEEDS: [i64; 4] = [12, 345, 2026, -88];
const TICKS: i32 = 3000;
const LABELS: [&str; 4] = ["panic", "avoidPlayer", "swim", "followLeader"];
const SCHOOL: i32 = 9;
const COD_SPEED: f64 = 0.7;

type Goals = Selectors<dyn Goal<World>>;

fn change(world: &mut World) {
    let script = &mut world.script;
    match script.next_int_bounded(16) {
        0 => world.panic = script.next_int_bounded(6) == 0,
        1 => world.body.water = script.next_int_bounded(4) != 0,
        2 => world.body.eye_water = script.next_int_bounded(4) != 0,
        3 => {
            let other = &mut world.pigs[script.next_int_bounded(SCHOOL) as usize];
            other.alive = script.next_int_bounded(5) != 0;
        }
        4 => {
            let player = &mut world.players[script.next_int_bounded(2) as usize];
            let [x, y, z] = player.position;
            player.position = [x + offset(script, 6.0), y, z + offset(script, 6.0)];
        }
        5 => {
            let player = &mut world.players[script.next_int_bounded(2) as usize];
            player.spectator = script.next_int_bounded(4) == 0;
        }
        6 => {
            let player = &mut world.players[script.next_int_bounded(2) as usize];
            player.creative = script.next_int_bounded(3) == 0;
        }
        7 | 8 => {
            let other = &mut world.pigs[script.next_int_bounded(SCHOOL) as usize];
            let [x, y, z] = other.position;
            other.position = [
                x + offset(script, 4.0),
                y + offset(script, 1.0),
                z + offset(script, 4.0),
            ];
        }
        9 => {
            let follower = world.pigs[script.next_int_bounded(SCHOOL) as usize].id;
            let leader = world.pigs[script.next_int_bounded(SCHOOL) as usize].id;
            if follower != leader && !world.other_follows(follower) {
                world.other_starts_following(follower, leader);
            }
        }
        10 => {
            let follower = world.pigs[script.next_int_bounded(SCHOOL) as usize].id;
            if world.other_follows(follower) {
                world.other_stops_following(follower);
            }
        }
        11 => world.body.delta = [0.0; 3],
        12 => world.no_action_time = 0,
        _ => {}
    }
    world.glimpses = world.players.iter().map(Player::glimpse).collect();
}

fn setup(seed: i64) -> World {
    let mut script = LegacyRandom::new(seed);
    let mut body = TestMob::new();
    body.position = [0.5, 2.0, 0.5];
    body.movement_speed = COD_SPEED;
    body.water = true;
    body.eye_water = true;
    body.set_y_rot(angle(&mut script));
    body.y_head_rot = angle(&mut script);
    body.y_body_rot = angle(&mut script);
    let pigs = (0..SCHOOL)
        .map(|index| {
            let x = offset(&mut script, 14.0);
            let y = f64::from(1 + script.next_int_bounded(4));
            let z = offset(&mut script, 14.0);
            Pig {
                id: 10 + index,
                position: [x, y, z],
                age: 0,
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
            Player {
                id: 20 + index,
                position: [x, 2.0, z],
                rotation: [0.0; 2],
                spectator: false,
                alive: true,
                visibility: 1.0,
                hands: [0, 0],
                creative: false,
            }
        })
        .collect();
    let mut controls = Controls::default();
    controls.movement.style = MoveStyle::Fish;
    World {
        id: 7,
        tick_count: 0,
        no_action_time: 0,
        body,
        controls,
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
            flooded: true,
            ..Hunt::default()
        },
        thinking: Default::default(),
    }
}

fn selectors(world: &mut World) -> Goals {
    let mut selectors: Goals = Selectors::default();
    let goals = &mut selectors.goals;
    goals.add_goal(0, Box::new(PanicGoal::new(1.25)));
    goals.add_goal(
        2,
        Box::new(AvoidEntityGoal::new(Threats::Players, 8.0, 1.6, 1.4)),
    );
    goals.add_goal(4, Box::new(FishSwimGoal::default()));
    goals.add_goal(5, Box::new(FollowFlockLeaderGoal::new(&mut world.random)));
    selectors
}

fn school(world: &World) -> String {
    std::iter::once(world.id)
        .chain(world.pigs.iter().map(|fish| fish.id))
        .map(|id| {
            let shoal = world.shoal(id);
            format!("{}:{}", shoal.leader.unwrap_or(-1), shoal.size)
        })
        .collect::<Vec<_>>()
        .join(",")
}

fn ours(seed: i64) -> Vec<String> {
    let mut world = setup(seed);
    let mut selectors = selectors(&mut world);
    let mut body = BodyRotationControl::default();
    let mut lines = Vec::new();
    for tick in 0..TICKS {
        change(&mut world);
        world.tick_count += 1;
        world.body.old = world.body.position;
        server_ai_step(&mut selectors, &mut world);
        if world.body.speed != 0.0 {
            let [mut x, mut y, mut z] = world.body.position;
            if world.navigating {
                x += (world.target[0] - x) * 0.25;
                y += (world.target[1] - y) * 0.25;
                z += (world.target[2] - z) * 0.25;
            }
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
        let movement = &world.controls.movement;
        let [dx, dy, dz] = mob.delta;
        lines.push(format!(
            "{seed} {tick} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} | {}",
            bits(mob.y_rot),
            bits(mob.x_rot),
            bits(mob.y_head_rot),
            bits(mob.y_body_rot),
            bits(mob.speed),
            bits(mob.zza),
            bits(mob.xxa),
            mob.jumping,
            world.no_action_time,
            bits64(movement.speed_modifier()),
            movement.has_wanted(),
            bits64(dx),
            bits64(dy),
            bits64(dz),
            school(&world),
            running.join(","),
            world.events.join(";"),
        ));
        world.events.clear();
    }
    lines
}

#[test]
fn fish_goals_match_vanilla() {
    let mut args = vec![TICKS.to_string()];
    args.extend(SEEDS.iter().map(i64::to_string));
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let vanilla = run_java(
        env!("CARGO_MANIFEST_DIR"),
        "tests/FishGoalParity.java",
        &args,
        &[],
    );
    let ours: Vec<String> = SEEDS.iter().flat_map(|&seed| ours(seed)).collect();
    compare_lines(&vanilla, &ours);
}
