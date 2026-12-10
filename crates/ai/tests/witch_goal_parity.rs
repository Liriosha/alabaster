use crate::support;

use std::collections::{HashMap, HashSet};

use calcite_ai::{
    BodyRotationControl, CombatView, Controlled, Controls, Goal, Hops, LookAtPlayerGoal,
    NearestAttackableWitchTargetGoal, NearestHealableRaiderTargetGoal, PathfindToRaidGoal, Prey,
    RandomLookAroundGoal, RandomStrollGoal, Selectors, Sensing, server_ai_step,
};
use calcite_parity::{compare_lines, run_java};
use calcite_random::{LegacyRandom, RandomSource};
use support::snow::{Monster, RAIDER};
use support::world::{Hunt, Player, World};
use support::{TestMob, angle, bits, offset};

const SEEDS: [i64; 4] = [17, 333, 6161, -4004];
const TICKS: i32 = 3000;
const GOALS: [&str; 4] = ["raid", "stroll", "lookAtPlayer", "lookAround"];
const TARGETS: [&str; 2] = ["heal", "attack"];
const RAIDERS: i32 = 3;
const FOLLOW_RANGE: f64 = 16.0;

fn shift(position: [f64; 3], script: &mut LegacyRandom, spread: f64) -> [f64; 3] {
    let [x, _, z] = position;
    let x = x + offset(script, spread);
    let z = z + offset(script, spread);
    [x, 0.0, z]
}

fn change(world: &mut World) {
    let script = &mut world.script;
    let coven = &mut world.hunt.coven;
    match script.next_int_bounded(20) {
        0 | 1 => {
            let raider = &mut world.hunt.monsters[script.next_int_bounded(RAIDERS) as usize];
            raider.position = shift(raider.position, script, 6.0);
        }
        2 => {
            let raider = &mut world.hunt.monsters[script.next_int_bounded(RAIDERS) as usize];
            raider.alive = script.next_int_bounded(5) != 0;
        }
        3 | 4 => {
            let player = &mut world.players[script.next_int_bounded(2) as usize];
            player.position = shift(player.position, script, 5.0);
        }
        5 => coven.active = script.next_int_bounded(4) != 0,
        6 => coven.over = script.next_int_bounded(6) == 0,
        7 => coven.joined = script.next_int_bounded(5) != 0,
        8 => coven.village = script.next_int_bounded(4) == 0,
        9 => world.hunt.target = None,
        10 => world.no_action_time = 0,
        _ => {}
    }
    world.glimpses = world.players.iter().map(Player::glimpse).collect();
}

fn setup(seed: i64) -> World {
    let mut script = LegacyRandom::new(seed);
    let mut body = TestMob::new();
    body.ground = true;
    body.only_stone = true;
    body.movement_speed = f64::from(0.2f32);
    body.eye_height = 1.62;
    body.width = 0.6;
    body.height = 1.95;
    body.set_y_rot(angle(&mut script));
    body.y_head_rot = angle(&mut script);
    body.y_body_rot = angle(&mut script);
    let x = offset(&mut script, 60.0).floor() as i32;
    let z = offset(&mut script, 60.0).floor() as i32;
    let coven = support::witch::Coven {
        joined: true,
        active: true,
        center: [x, 0, z],
        ..Default::default()
    };
    let monsters: Vec<Monster> = (0..RAIDERS)
        .map(|index| {
            let x = offset(&mut script, 20.0);
            let z = offset(&mut script, 20.0);
            Monster::witch(30 + index, [x, 0.0, z])
        })
        .collect();
    let players = (0..2)
        .map(|index| {
            let x = offset(&mut script, 16.0);
            let z = offset(&mut script, 16.0);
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
            follow_range: Some(FOLLOW_RANGE),
            monsters,
            coven,
            hunt_navigation: true,
            ..Hunt::default()
        },
        thinking: Default::default(),
    }
}

fn selectors() -> Selectors<dyn Goal<World>> {
    let mut selectors: Selectors<dyn Goal<World>> = Selectors::default();
    let goals = &mut selectors.goals;
    goals.add_goal(4, Box::new(PathfindToRaidGoal::default()));
    goals.add_goal(5, Box::new(RandomStrollGoal::water_avoiding(1.0)));
    goals.add_goal(6, Box::new(LookAtPlayerGoal::new(8.0)));
    goals.add_goal(6, Box::new(RandomLookAroundGoal::default()));
    selectors.targets.add_goal(
        2,
        Box::new(NearestHealableRaiderTargetGoal::new(
            Prey::Class(RAIDER),
            true,
            None,
        )),
    );
    selectors.targets.add_goal(
        3,
        Box::new(NearestAttackableWitchTargetGoal::new(
            Prey::Players,
            10,
            true,
            None,
        )),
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
        world.hunt.coven.heal_cooldown -= 1;
        world.hunt.coven.may_attack = world.hunt.coven.heal_cooldown <= 0;
        world.hunt.game_time += 1;
        world.tick_count += 1;
        world.body.old = world.body.position;
        server_ai_step(&mut selectors, &mut world);
        if world.body.zza != 0.0 {
            world.body.position = shift(world.body.position, &mut world.script, 0.3);
        }
        body.tick(&mut world.body);
        let mob = &world.body;
        lines.push(format!(
            "{seed} {tick} {} {} {} {} {} {} {} {} {} {} {} {} | {}",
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
            world.hunt.coven.heal_cooldown,
            running(&selectors).join(","),
            world.events.join(";"),
        ));
        world.events.clear();
    }
    lines
}

#[test]
fn witch_and_raid_goals_match_vanilla() {
    let mut args = vec![TICKS.to_string()];
    args.extend(SEEDS.iter().map(i64::to_string));
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let vanilla = run_java(
        env!("CARGO_MANIFEST_DIR"),
        "tests/WitchGoalParity.java",
        &args,
        &[],
    );
    let ours: Vec<String> = SEEDS.iter().flat_map(|&seed| ours(seed)).collect();
    compare_lines(&vanilla, &ours);
}
