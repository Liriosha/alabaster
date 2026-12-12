use crate::support;

use std::collections::HashSet;

use calcite_ai::{
    CombatView, Controlled, Controls, GhastLookGoal, GhastShootFireballGoal, Goal, MoveStyle,
    NearestAttackableTargetGoal, Prey, RandomFloatAroundGoal, Selectors, Sensing, server_ai_step,
};
use calcite_parity::{compare_lines, run_java};
use calcite_random::{LegacyRandom, RandomSource};
use support::world::{Hunt, Player, World, bits64};
use support::{TestMob, angle, bits, offset};

const SEEDS: [i64; 4] = [4, 91, 2077, -530];
const TICKS: i32 = 3000;
const GOALS: [&str; 3] = ["float", "look", "shoot"];
const TARGETS: [&str; 1] = ["player"];
const ALTITUDE: f64 = 40.0;
const FLOOR: f64 = 30.0;
const CEILING: f64 = 50.0;
const DRAG: f64 = 0.9;
const SIZE: f32 = 4.0;
const EYE_HEIGHT: f32 = 2.6;
const FLYING_SPEED: f64 = 0.06;
const FOLLOW_RANGE: f64 = 100.0;
const TARGET_INTERVAL: i32 = 10;
const TARGET_HEIGHT: f64 = 4.0;

fn player(id: i32, position: [f64; 3]) -> Player {
    Player {
        id,
        position,
        rotation: [0.0; 2],
        spectator: false,
        alive: true,
        visibility: 1.0,
        hands: [0, 0],
        creative: false,
    }
}

fn change(world: &mut World) {
    let script = &mut world.script;
    match script.next_int_bounded(12) {
        0..=3 => {
            let player = &mut world.players[script.next_int_bounded(2) as usize];
            let x = player.position[0] + offset(script, 6.0);
            let y = ALTITUDE + offset(script, 14.0);
            let z = player.position[2] + offset(script, 6.0);
            player.position = [x, y, z];
        }
        4 => {
            let player = &mut world.players[script.next_int_bounded(2) as usize];
            player.spectator = script.next_int_bounded(6) == 0;
        }
        5 => {
            let player = &mut world.players[script.next_int_bounded(2) as usize];
            player.creative = script.next_int_bounded(5) == 0;
        }
        6 => world.hunt.peaceful = script.next_int_bounded(8) == 0,
        _ => {}
    }
    world.glimpses = world.players.iter().map(Player::glimpse).collect();
}

fn setup(seed: i64) -> World {
    let mut script = LegacyRandom::new(seed);
    let mut body = TestMob::new();
    body.only_stone = true;
    body.position = [0.5, ALTITUDE, 0.5];
    body.width = SIZE;
    body.height = SIZE;
    body.eye_height = EYE_HEIGHT;
    body.flying_speed = FLYING_SPEED;
    body.set_y_rot(angle(&mut script));
    body.y_head_rot = angle(&mut script);
    body.y_body_rot = angle(&mut script);
    let players = (0..2)
        .map(|index| {
            let x = offset(&mut script, 40.0);
            let y = ALTITUDE + offset(&mut script, 14.0);
            let z = offset(&mut script, 40.0);
            player(20 + index, [x, y, z])
        })
        .collect();
    let mut controls = Controls::default();
    controls.movement.style = MoveStyle::Ghast {
        float_duration: 0,
        careful: false,
        stopped: false,
    };
    let mut world = World {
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
        hops: Default::default(),
        garden: false,
        placed: Default::default(),
        lava: false,
        in_lava: false,
        hunt: Hunt::default(),
        thinking: Default::default(),
    };
    world.hunt.follow_range = Some(FOLLOW_RANGE);
    world
}

fn selectors() -> Selectors<dyn Goal<World>> {
    let mut selectors: Selectors<dyn Goal<World>> = Selectors::default();
    let goals = &mut selectors.goals;
    goals.add_goal(5, Box::new(RandomFloatAroundGoal::new(0)));
    goals.add_goal(7, Box::new(GhastLookGoal));
    goals.add_goal(7, Box::new(GhastShootFireballGoal::default()));
    let nearest = NearestAttackableTargetGoal::with(Prey::Players, TARGET_INTERVAL, true, None)
        .within_height(TARGET_HEIGHT);
    selectors.targets.add_goal(1, Box::new(nearest));
    selectors
}

fn running(selectors: &Selectors<dyn Goal<World>>) -> Vec<&'static str> {
    let goals = (0..selectors.goals.len())
        .filter(|&index| selectors.goals.is_running(index))
        .map(|index| GOALS[index]);
    let targets = (0..selectors.targets.len())
        .filter(|&index| selectors.targets.is_running(index))
        .map(|index| TARGETS[index]);
    goals.chain(targets).collect()
}

fn ours(seed: i64) -> Vec<String> {
    let mut world = setup(seed);
    let mut selectors = selectors();
    let mut lines = Vec::new();
    for tick in 0..TICKS {
        change(&mut world);
        world.hunt.game_time += 1;
        world.tick_count += 1;
        world.body.old = world.body.position;
        server_ai_step(&mut selectors, &mut world);
        let delta = world.body.delta;
        let [x, y, z] = [0, 1, 2].map(|axis| world.body.position[axis] + delta[axis]);
        let y = if !(FLOOR..=CEILING).contains(&y) {
            ALTITUDE
        } else {
            y
        };
        world.body.position = [x, y, z];
        world.body.delta = delta.map(|axis| axis * DRAG);
        let mob = &world.body;
        let movement = &world.controls.movement;
        let wanted = movement.wanted();
        lines.push(format!(
            "{seed} {tick} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} | {}",
            bits(mob.y_rot),
            bits(mob.x_rot),
            bits(mob.y_head_rot),
            bits(mob.y_body_rot),
            bits64(mob.delta[0]),
            bits64(mob.delta[1]),
            bits64(mob.delta[2]),
            bits64(x),
            bits64(y),
            bits64(z),
            movement.has_wanted(),
            bits64(wanted[0]),
            bits64(wanted[1]),
            bits64(wanted[2]),
            world.target().unwrap_or(-1),
            running(&selectors).join(","),
            world.events.join(";"),
        ));
        world.events.clear();
    }
    lines
}

#[test]
fn ghast_goals_match_vanilla() {
    let mut args = vec![TICKS.to_string()];
    args.extend(SEEDS.iter().map(i64::to_string));
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let vanilla = run_java(
        env!("CARGO_MANIFEST_DIR"),
        "tests/GhastGoalParity.java",
        &args,
        &[],
    );
    let ours: Vec<String> = SEEDS.iter().flat_map(|&seed| ours(seed)).collect();
    compare_lines(&vanilla, &ours);
}
