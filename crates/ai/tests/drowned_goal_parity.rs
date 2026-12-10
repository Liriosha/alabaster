use crate::support;

use std::collections::HashSet;

use calcite_ai::{
    BodyRotationControl, CombatView, Combatant, Controlled, Controls, DrownedAttackGoal,
    DrownedGoToBeachGoal, DrownedGoToWaterGoal, DrownedSwimUpGoal, DrownedTridentAttackGoal, Goal,
    HurtByTargetGoal, LookAtPlayerGoal, NearestAttackableTargetGoal, Prey, RandomLookAroundGoal,
    RandomStrollGoal, RemoveBlockGoal, Selectors, Sensing, server_ai_step,
};
use calcite_parity::{compare_lines, run_java};
use calcite_random::{LegacyRandom, RandomSource};
use support::snow::Monster;
use support::world::{Hunt, Player, World, bits64};
use support::{TestMob, angle, bits, offset};

const SEEDS: [i64; 4] = [5, 83, 2311, -620];
const TICKS: i32 = 4000;
const GOALS: [&str; 9] = [
    "turtleEgg",
    "lookAtPlayer",
    "lookAround",
    "goToWater",
    "trident",
    "attack",
    "beach",
    "swimUp",
    "stroll",
];
const TARGETS: [&str; 6] = ["hurtBy", "player", "villager", "golem", "axolotl", "turtle"];
const NO_KINDS: &[&str] = &[];
const KIN: &[&str] = &[support::drowned::KIN];
const KIN_ID: i32 = 30;
const SURFACE: f64 = 6.0;
const CEILING: f64 = 7.0;
const DRAG: f64 = 0.9;
const ROCK_Y: i32 = 5;

fn change(world: &mut World) {
    let script = &mut world.script;
    match script.next_int_bounded(24) {
        0 | 1 => {
            let player = &mut world.players[script.next_int_bounded(2) as usize];
            let x = player.position[0] + offset(script, 4.0);
            let z = player.position[2] + offset(script, 4.0);
            player.position = [x, script.next_double() * SURFACE, z];
        }
        2 => {
            let player = &mut world.players[script.next_int_bounded(2) as usize];
            player.spectator = script.next_int_bounded(6) == 0;
        }
        3 => {
            let player = &mut world.players[script.next_int_bounded(2) as usize];
            player.visibility = if script.next_boolean() { 1.0 } else { 0.3 };
        }
        4 => {
            let player = &mut world.players[script.next_int_bounded(2) as usize];
            player.alive = script.next_int_bounded(6) != 0;
        }
        5 => {
            let id = match script.next_int_bounded(3) as usize {
                index @ (0 | 1) => world.players[index].id,
                _ => KIN_ID,
            };
            world.hunt.last_hurt_by = Some((id, world.tick_count));
        }
        6 => {
            let player = &mut world.players[script.next_int_bounded(2) as usize];
            player.creative = script.next_int_bounded(5) == 0;
        }
        7 => world.hunt.peaceful = script.next_int_bounded(8) == 0,
        8 => world.hunt.dark = script.next_boolean(),
        9 => world.hunt.reef.trident = script.next_int_bounded(4) != 0,
        10 => {
            let id = world.players[script.next_int_bounded(2) as usize].id;
            if script.next_boolean() {
                world.hunt.reef.wet.insert(id);
            } else {
                world.hunt.reef.wet.remove(&id);
            }
        }
        11 => world.body.position[1] = script.next_double() * CEILING,
        12 => {
            let x = world.body.position[0].floor() as i32 + script.next_int_bounded(7) - 3;
            let z = world.body.position[2].floor() as i32 + script.next_int_bounded(7) - 3;
            world.hunt.reef.rocks.insert([x, ROCK_Y, z]);
            world.body.solids.insert([x, ROCK_Y, z], true);
        }
        13 => {
            for rock in world.hunt.reef.rocks.drain() {
                world.body.solids.remove(&rock);
            }
        }
        14 => world.no_action_time = 0,
        _ => {}
    }
    let wet = &world.hunt.reef.wet;
    world.glimpses = world
        .players
        .iter()
        .map(|player| {
            let mut glimpse = player.glimpse();
            glimpse.in_water = wet.contains(&player.id);
            glimpse
        })
        .collect();
}

fn setup(seed: i64) -> World {
    let mut script = LegacyRandom::new(seed);
    let mut body = TestMob::new();
    body.ground = true;
    body.only_stone = true;
    body.movement_speed = 0.23;
    body.eye_height = 1.74;
    body.width = 0.6;
    body.set_y_rot(angle(&mut script));
    body.y_head_rot = angle(&mut script);
    body.y_body_rot = angle(&mut script);
    let trident = script.next_boolean();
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
    let kin_x = offset(&mut script, 16.0);
    let kin_z = offset(&mut script, 16.0);
    let mut world = World {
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
            flooded: true,
            ..Hunt::default()
        },
        thinking: Default::default(),
    };
    world
        .hunt
        .monsters
        .push(Monster::zombie(KIN_ID, [kin_x, 0.0, kin_z]));
    world.hunt.reef.on = true;
    world.hunt.reef.trident = trident;
    world.hunt.reef.kin = Some(KIN_ID);
    world
}

fn never(_target: &Combatant) -> bool {
    false
}

fn selectors() -> Selectors<dyn Goal<World>> {
    let mut selectors: Selectors<dyn Goal<World>> = Selectors::default();
    let goals = &mut selectors.goals;
    goals.add_goal(4, Box::new(RemoveBlockGoal::new(1.0, 3, 1.14)));
    goals.add_goal(8, Box::new(LookAtPlayerGoal::new(8.0)));
    goals.add_goal(8, Box::new(RandomLookAroundGoal::default()));
    goals.add_goal(1, Box::new(DrownedGoToWaterGoal::new(1.0)));
    goals.add_goal(2, Box::new(DrownedTridentAttackGoal::new(1.0)));
    goals.add_goal(2, Box::new(DrownedAttackGoal::new(1.0, false)));
    goals.add_goal(5, Box::new(DrownedGoToBeachGoal::new(1.0)));
    goals.add_goal(6, Box::new(DrownedSwimUpGoal::new(1.0)));
    goals.add_goal(7, Box::new(RandomStrollGoal::new(1.0)));
    let targets = &mut selectors.targets;
    targets.add_goal(
        1,
        Box::new(HurtByTargetGoal::alerting_others(NO_KINDS).ignoring_damage_from(KIN)),
    );
    targets.add_goal(
        2,
        Box::new(
            NearestAttackableTargetGoal::with(Prey::Players, 10, true, None).in_water_by_day(),
        ),
    );
    targets.add_goal(
        3,
        Box::new(NearestAttackableTargetGoal::new(
            Prey::Kinds(NO_KINDS),
            false,
        )),
    );
    targets.add_goal(
        3,
        Box::new(NearestAttackableTargetGoal::new(
            Prey::Kinds(NO_KINDS),
            true,
        )),
    );
    targets.add_goal(
        3,
        Box::new(NearestAttackableTargetGoal::new(
            Prey::Kinds(NO_KINDS),
            true,
        )),
    );
    targets.add_goal(
        5,
        Box::new(NearestAttackableTargetGoal::with(
            Prey::Kinds(NO_KINDS),
            10,
            true,
            Some(never),
        )),
    );
    selectors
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
        let wet = world.body.position[1] < SURFACE;
        world.hunt.den.water = wet;
        world.body.water = wet;
        server_ai_step(&mut selectors, &mut world);
        let delta = world.body.delta;
        let [x, y, z] = world.body.position;
        let (mut x, mut y, mut z) = (x + delta[0], y + delta[1], z + delta[2]);
        if world.body.zza != 0.0 {
            if world.navigating {
                x += (world.target[0] - x) * 0.25;
                y += (world.target[1] - y) * 0.25;
                z += (world.target[2] - z) * 0.25;
            }
            x += offset(&mut world.script, 0.3);
            z += offset(&mut world.script, 0.3);
        }
        let y = 0.0_f64.max(CEILING.min(y));
        world.body.ground = y == 0.0;
        let delta = delta.map(|axis| axis * DRAG);
        world.body.delta = delta;
        world.body.position = [x, y, z];
        body.tick(&mut world.body);
        let goals = (0..selectors.goals.len())
            .filter(|&index| selectors.goals.is_running(index))
            .map(|index| GOALS[index]);
        let targets = (0..selectors.targets.len())
            .filter(|&index| selectors.targets.is_running(index))
            .map(|index| TARGETS[index]);
        let running: Vec<&str> = goals.chain(targets).collect();
        let mob = &world.body;
        let movement = &world.controls.movement;
        lines.push(format!(
            "{seed} {tick} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} | {}",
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
            bits64(delta[0]),
            bits64(delta[1]),
            bits64(delta[2]),
            bits64(x),
            bits64(y),
            bits64(z),
            world.hunt.reef.searching,
            world.hunt.using,
            world.target().unwrap_or(-1),
            running.join(","),
            world.events.join(";"),
        ));
        world.events.clear();
    }
    lines
}

#[test]
fn drowned_goals_match_vanilla() {
    let mut args = vec![TICKS.to_string()];
    args.extend(SEEDS.iter().map(i64::to_string));
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let vanilla = run_java(
        env!("CARGO_MANIFEST_DIR"),
        "tests/DrownedGoalParity.java",
        &args,
        &[],
    );
    let ours: Vec<String> = SEEDS.iter().flat_map(|&seed| ours(seed)).collect();
    compare_lines(&vanilla, &ours);
}
