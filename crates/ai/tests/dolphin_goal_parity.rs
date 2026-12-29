use crate::support;

use std::collections::{HashMap, HashSet};

use calcite_ai::{
    BodyRotationControl, BreathAirGoal, CombatView, Controlled, Controls, DolphinJumpGoal,
    DolphinSwimWithPlayerGoal, FollowPlayerRiddenEntityGoal, Goal, Hops, HurtByTargetGoal,
    LookAtPlayerGoal, LookStyle, MoveStyle, RandomLookAroundGoal, RandomSwimmingGoal, Ridden,
    Selectors, Sensing, SmoothSwimming, TryFindLiquidGoal, server_ai_step, valid_target,
};
use calcite_parity::{compare_lines, run_java};
use calcite_random::{LegacyRandom, RandomSource};
use support::dolphin::{Boat, Pod};
use support::snow::{ENEMY, Monster};
use support::world::{Hunt, Player, World, bits64};
use support::{TestMob, angle, bits, offset};

const SEEDS: [i64; 4] = [3, 404, 7070, -515];
const TICKS: i32 = 3000;
const GOALS: [&str; 8] = [
    "breathAir",
    "findLiquid",
    "swimWithPlayer",
    "swim",
    "lookAround",
    "lookAtPlayer",
    "jump",
    "ridden",
];
const MAX_AIR: i32 = 4800;
const DOLPHIN_SPEED: f32 = 1.2;
const DOLPHIN_HEAD_LIMIT: i32 = 1;
const MONSTER: i32 = 50;
const FOLLOW_RANGE: f64 = 16.0;

type Goals = Selectors<dyn Goal<World>>;

fn player_index(world: &mut World) -> usize {
    world.script.next_int_bounded(2) as usize
}

fn player_id(world: &mut World) -> i32 {
    let index = player_index(world);
    world.players[index].id
}

fn change(world: &mut World) {
    match world.script.next_int_bounded(20) {
        0 | 1 => {
            let index = player_index(world);
            let script = &mut world.script;
            let [x, _, z] = world.players[index].position;
            let x = x + offset(script, 6.0);
            let y = f64::from(script.next_int_bounded(8));
            let z = z + offset(script, 6.0);
            world.players[index].position = [x, y, z];
        }
        2 => {
            let id = player_id(world);
            if world.script.next_int_bounded(3) != 0 {
                world.hunt.pod.swimmers.insert(id);
            } else {
                world.hunt.pod.swimmers.remove(&id);
            }
        }
        3 => {
            let index = player_index(world);
            world.players[index].spectator = world.script.next_int_bounded(6) == 0;
        }
        4 => {
            let index = player_index(world);
            world.players[index].visibility = if world.script.next_boolean() {
                1.0
            } else {
                0.3
            };
        }
        5 => {
            let index = player_index(world);
            world.players[index].alive = world.script.next_int_bounded(6) != 0;
        }
        6 => {
            let index = player_index(world);
            world.players[index].creative = world.script.next_int_bounded(5) == 0;
        }
        7 => {
            let target = if world.script.next_int_bounded(3) == 0 {
                None
            } else {
                Some(player_id(world))
            };
            world.glimpses = world.players.iter().map(Player::glimpse).collect();
            world.hunt.target = valid_target(world, target);
        }
        8 => {
            let script = &mut world.script;
            world.hunt.pod.air = if script.next_int_bounded(4) == 0 {
                script.next_int_bounded(300)
            } else {
                MAX_AIR
            };
        }
        9 => world.body.ground = world.script.next_int_bounded(4) == 0,
        10 => world.body.water = world.script.next_int_bounded(5) != 0,
        11 => world.body.eye_water = world.script.next_int_bounded(5) != 0,
        12 => world.body.delta = [0.0; 3],
        13 => world.body.position[1] = f64::from(1 + world.script.next_int_bounded(7)),
        14 => world.body.x_rot = (world.script.next_float() - 0.5) * 40.0,
        15 => world.no_action_time = 0,
        16 => {
            let index = world.script.next_int_bounded(2) as usize;
            let [x, _, z] = world.body.position;
            let script = &mut world.script;
            let x = x + offset(script, 14.0);
            let y = f64::from(2 + script.next_int_bounded(5));
            let z = z + offset(script, 14.0);
            world.hunt.pod.boats[index].position = [x, y, z];
        }
        17 => {
            let index = world.script.next_int_bounded(2) as usize;
            let rider = if world.script.next_int_bounded(3) == 0 {
                None
            } else {
                Some(player_id(world))
            };
            world.hunt.pod.boats[index].rider = rider;
        }
        18 => {
            let id = player_id(world);
            let script = &mut world.script;
            let riding = script.next_int_bounded(4) != 0;
            let speed = if script.next_boolean() {
                [offset(script, 0.4), 0.0, offset(script, 0.4)]
            } else {
                [0.0; 3]
            };
            let y_rot = angle(script);
            let pod = &mut world.hunt.pod;
            if riding {
                pod.riding.insert(id);
            } else {
                pod.riding.remove(&id);
            }
            pod.speeds.insert(id, speed);
            let player = world
                .players
                .iter_mut()
                .find(|player| player.id == id)
                .expect("a scripted player");
            player.rotation[0] = y_rot;
        }
        19 => {
            let attacker = if world.script.next_boolean() {
                player_id(world)
            } else {
                MONSTER
            };
            world.hunt.last_hurt_by = Some((attacker, world.tick_count));
        }
        _ => {}
    }
    world.glimpses = world.players.iter().map(Player::glimpse).collect();
}

fn setup(seed: i64) -> World {
    let mut script = LegacyRandom::new(seed);
    let mut body = TestMob::new();
    body.position = [0.5, 5.0, 0.5];
    body.movement_speed = f64::from(DOLPHIN_SPEED);
    body.water = true;
    body.eye_water = true;
    body.eye_height = 0.3;
    body.width = 0.9;
    body.height = 0.6;
    body.head_x_limit = DOLPHIN_HEAD_LIMIT;
    body.head_y_limit = DOLPHIN_HEAD_LIMIT;
    body.set_y_rot(angle(&mut script));
    body.y_head_rot = angle(&mut script);
    body.y_body_rot = angle(&mut script);
    let players: Vec<Player> = (0..2)
        .map(|index| {
            let x = offset(&mut script, 16.0);
            let z = offset(&mut script, 16.0);
            Player {
                id: 20 + index,
                position: [x, 3.0, z],
                rotation: [0.0; 2],
                spectator: false,
                alive: true,
                visibility: 1.0,
                hands: [0, 0],
                creative: false,
            }
        })
        .collect();
    let swimmers = players.iter().map(|player| player.id).collect();
    let boats = (0..2)
        .map(|index| {
            let x = offset(&mut script, 14.0);
            let z = offset(&mut script, 14.0);
            Boat {
                id: 40 + index,
                position: [x, 3.0, z],
                rider: None,
            }
        })
        .collect();
    let mut controls = Controls::default();
    controls.movement.style = MoveStyle::SmoothSwimming(SmoothSwimming {
        max_turn_x: 85,
        max_turn_y: 10,
        in_water_speed_modifier: 0.02,
        outside_water_speed_modifier: 0.1,
        apply_gravity: true,
    });
    controls.look.style = LookStyle::SmoothSwimming {
        max_y_rot_from_center: 10,
    };
    let monster = Monster::zombie(
        MONSTER,
        [offset(&mut script, 12.0), 0.0, offset(&mut script, 12.0)],
    );
    let pod = Pod {
        air: MAX_AIR,
        swimmers,
        level_random: LegacyRandom::new(seed + 3),
        boats,
        ..Pod::default()
    };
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
            flooded: true,
            pod,
            monsters: vec![monster],
            follow_range: Some(FOLLOW_RANGE),
            ..Hunt::default()
        },
        thinking: Default::default(),
    }
}

fn selectors() -> Goals {
    let mut selectors: Goals = Selectors::default();
    let goals = &mut selectors.goals;
    goals.add_goal(0, Box::new(BreathAirGoal));
    goals.add_goal(0, Box::new(TryFindLiquidGoal));
    goals.add_goal(2, Box::new(DolphinSwimWithPlayerGoal::new(4.0)));
    goals.add_goal(4, Box::new(RandomSwimmingGoal::new(1.0, 10)));
    goals.add_goal(4, Box::new(RandomLookAroundGoal::default()));
    goals.add_goal(5, Box::new(LookAtPlayerGoal::new(6.0)));
    goals.add_goal(5, Box::new(DolphinJumpGoal::new(10)));
    goals.add_goal(
        8,
        Box::new(FollowPlayerRiddenEntityGoal::new(Ridden::Boats)),
    );
    selectors.targets.add_goal(
        1,
        Box::new(HurtByTargetGoal::alerting_others(&[]).ignoring_damage_from(&[ENEMY])),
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
        server_ai_step(&mut selectors, &mut world);
        if world.body.speed != 0.0 {
            let [mut x, y, mut z] = world.body.position;
            if world.navigating {
                x += (world.target[0] - x) * 0.25;
                z += (world.target[2] - z) * 0.25;
            }
            let x = x + offset(&mut world.script, 0.3);
            let z = z + offset(&mut world.script, 0.3);
            world.body.position = [x, y, z];
        }
        body.tick(&mut world.body);
        let mut running: Vec<&str> = (0..selectors.goals.len())
            .filter(|&index| selectors.goals.is_running(index))
            .map(|index| GOALS[index])
            .collect();
        running.extend(
            (0..selectors.targets.len())
                .filter(|&index| selectors.targets.is_running(index))
                .map(|_| "hurtBy"),
        );
        let target = world.target().unwrap_or(-1);
        let mob = &world.body;
        let movement = &world.controls.movement;
        let [dx, dy, dz] = mob.delta;
        lines.push(format!(
            "{seed} {tick} {} {} {} {} {} {} {} {} {} {} {target} {} {} {} {} {} {} {} | {}",
            bits(mob.y_rot),
            bits(mob.x_rot),
            bits(mob.y_head_rot),
            bits(mob.y_body_rot),
            bits(mob.speed),
            bits(mob.zza),
            bits(mob.xxa),
            bits(mob.yya),
            mob.jumping,
            world.no_action_time,
            bits64(mob.position[1]),
            bits64(movement.speed_modifier()),
            movement.has_wanted(),
            bits64(dx),
            bits64(dy),
            bits64(dz),
            running.join(","),
            world.events.join(";"),
        ));
        world.events.clear();
    }
    lines
}

#[test]
fn dolphin_goals_match_vanilla() {
    let mut args = vec![TICKS.to_string()];
    args.extend(SEEDS.iter().map(i64::to_string));
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let vanilla = run_java(
        env!("CARGO_MANIFEST_DIR"),
        "tests/DolphinGoalParity.java",
        &args,
        &[],
    );
    let ours: Vec<String> = SEEDS.iter().flat_map(|&seed| ours(seed)).collect();
    compare_lines(&vanilla, &ours);
}
