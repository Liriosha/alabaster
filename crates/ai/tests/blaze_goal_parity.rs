use crate::support;

use std::collections::HashSet;

use calcite_ai::{
    BlazeAttackGoal, BlazeHover, BodyRotationControl, CombatView, Controlled, Controls, Goal, Home,
    HurtByTargetGoal, LookAtPlayerGoal, MoveTowardsRestrictionGoal, NearestAttackableTargetGoal,
    Prey, RandomLookAroundGoal, RandomStrollGoal, Selectors, Sensing, server_ai_step,
};
use calcite_parity::{compare_lines, run_java};
use calcite_random::{LegacyRandom, RandomSource};
use support::world::{Hunt, Player, World, bits64};
use support::{TestMob, angle, bits, offset};

const SEEDS: [i64; 4] = [6, 81, 1717, -2020];
const TICKS: i32 = 3000;
const GOALS: [&str; 5] = [
    "attack",
    "restriction",
    "stroll",
    "lookAtPlayer",
    "lookAround",
];
const TARGETS: [&str; 2] = ["hurtBy", "player"];
const NO_KINDS: &[&str] = &[];

fn change(world: &mut World) {
    let script = &mut world.script;
    match script.next_int_bounded(20) {
        0..=2 => {
            let player = &mut world.players[script.next_int_bounded(2) as usize];
            let x = player.position[0] + offset(script, 5.0);
            let y = f64::from(script.next_int_bounded(8)) * 0.5;
            let z = player.position[2] + offset(script, 5.0);
            player.position = [x, y, z];
        }
        3 => {
            let player = &mut world.players[script.next_int_bounded(2) as usize];
            player.spectator = script.next_int_bounded(6) == 0;
        }
        4 => {
            let player = &mut world.players[script.next_int_bounded(2) as usize];
            player.visibility = if script.next_boolean() { 1.0 } else { 0.3 };
        }
        5 => {
            let player = &mut world.players[script.next_int_bounded(2) as usize];
            player.alive = script.next_int_bounded(6) != 0;
        }
        6 => {
            let id = world.players[script.next_int_bounded(2) as usize].id;
            world.hunt.last_hurt_by = Some((id, world.tick_count));
        }
        7 => {
            let player = &mut world.players[script.next_int_bounded(2) as usize];
            player.creative = script.next_int_bounded(5) == 0;
        }
        8 => world.hunt.peaceful = script.next_int_bounded(8) == 0,
        9 => world.hunt.silent = script.next_int_bounded(3) == 0,
        10 => {
            world.home = if script.next_int_bounded(3) == 0 {
                None
            } else {
                let x = script.next_int_bounded(31) - 15;
                let z = script.next_int_bounded(31) - 15;
                Some(Home {
                    center: [x, 0, z],
                    radius: 2 + script.next_int_bounded(6),
                })
            };
        }
        11 => world.body.delta = [0.0; 3],
        12 => world.body.ground = script.next_boolean(),
        _ => {}
    }
    world.glimpses = world.players.iter().map(Player::glimpse).collect();
}

fn setup(seed: i64) -> World {
    let mut script = LegacyRandom::new(seed);
    let mut body = TestMob::new();
    body.ground = true;
    body.only_stone = true;
    body.movement_speed = 0.23;
    body.eye_height = 1.53;
    body.width = 0.6;
    body.height = 1.8;
    body.set_y_rot(angle(&mut script));
    body.y_head_rot = angle(&mut script);
    body.y_body_rot = angle(&mut script);
    let players = (0..2)
        .map(|index| {
            let x = offset(&mut script, 24.0);
            let z = offset(&mut script, 24.0);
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
        hops: Default::default(),
        garden: false,
        placed: Default::default(),
        lava: false,
        in_lava: false,
        hunt: Hunt {
            hover: Some(BlazeHover::default()),
            follow_range: Some(48.0),
            ..Hunt::default()
        },
        thinking: Default::default(),
    }
}

fn selectors() -> Selectors<dyn Goal<World>> {
    let mut selectors: Selectors<dyn Goal<World>> = Selectors::default();
    let goals = &mut selectors.goals;
    goals.add_goal(4, Box::new(BlazeAttackGoal::default()));
    goals.add_goal(5, Box::new(MoveTowardsRestrictionGoal::new(1.0)));
    goals.add_goal(7, Box::new(RandomStrollGoal::water_avoiding_with(1.0, 0.0)));
    goals.add_goal(8, Box::new(LookAtPlayerGoal::new(8.0)));
    goals.add_goal(8, Box::new(RandomLookAroundGoal::default()));
    let targets = &mut selectors.targets;
    targets.add_goal(1, Box::new(HurtByTargetGoal::alerting_others(NO_KINDS)));
    targets.add_goal(
        2,
        Box::new(NearestAttackableTargetGoal::new(Prey::Players, true)),
    );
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
    let mut body = BodyRotationControl::default();
    let mut lines = Vec::new();
    for tick in 0..TICKS {
        change(&mut world);
        world.hunt.game_time += 1;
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
        let mob = &world.body;
        lines.push(format!(
            "{seed} {tick} {} {} {} {} {} {} {} {} {} {} {} {} {} | {}",
            bits(mob.y_rot),
            bits(mob.x_rot),
            bits(mob.y_head_rot),
            bits(mob.y_body_rot),
            bits(mob.speed),
            bits(mob.zza),
            bits(mob.xxa),
            mob.jumping,
            world.no_action_time,
            world.target().unwrap_or(-1),
            world.hunt.charged,
            bits64(mob.delta[1]),
            running(&selectors).join(","),
            world.events.join(";"),
        ));
        world.events.clear();
    }
    lines
}

#[test]
fn blaze_goals_match_vanilla() {
    let mut args = vec![TICKS.to_string()];
    args.extend(SEEDS.iter().map(i64::to_string));
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let vanilla = run_java(
        env!("CARGO_MANIFEST_DIR"),
        "tests/BlazeGoalParity.java",
        &args,
        &[],
    );
    let ours: Vec<String> = SEEDS.iter().flat_map(|&seed| ours(seed)).collect();
    compare_lines(&vanilla, &ours);
}
