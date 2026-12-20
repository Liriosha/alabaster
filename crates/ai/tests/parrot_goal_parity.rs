use crate::support;

use std::collections::HashSet;

use calcite_ai::{
    BodyRotationControl, Controlled, Controls, FloatGoal, FollowMobGoal, FollowOwnerGoal, Goal,
    LandOnOwnersShoulderGoal, LookAtPlayerGoal, MobView, MoveStyle, Selectors, Sensing,
    SitWhenOrderedToGoal, WaterAvoidingRandomFlyingGoal, server_ai_step,
};
use calcite_parity::{compare_lines, run_java};
use calcite_random::{LegacyRandom, RandomSource};
use support::pack::OWNER;
use support::parrot::{Flier, Flock};
use support::world::{Hunt, Player, World};
use support::{TestMob, angle, bits, offset};

const SEEDS: [i64; 4] = [12, 345, 6789, -1011];
const TICKS: i32 = 3000;
const GOALS: [&str; 7] = [
    "float",
    "lookAtPlayer",
    "sit",
    "followOwner",
    "wander",
    "shoulder",
    "followMob",
];
const OWNER_SPREAD: f64 = 16.0;
const OWNER_REACH_SQR: f64 = 132.25;
const PIGS: i32 = 2;
const FOLLOW_RANGE: f64 = 16.0;

fn player(id: i32, x: f64, z: f64) -> Player {
    Player {
        id,
        position: [x, 0.0, z],
        rotation: [0.0; 2],
        spectator: false,
        alive: true,
        visibility: 1.0,
        hands: [0, 0],
        creative: false,
    }
}

fn owner_mut(world: &mut World) -> &mut Player {
    world
        .players
        .iter_mut()
        .find(|player| player.id == OWNER)
        .expect("the owner plays")
}

fn place_owner(world: &mut World, spread: f64) {
    let [x, _, z] = world.body.position;
    let x = x + offset(&mut world.script, spread);
    let z = z + offset(&mut world.script, spread);
    owner_mut(world).position = [x, 0.0, z];
}

fn pig_index(world: &mut World) -> usize {
    world.script.next_int_bounded(PIGS) as usize
}

fn change(world: &mut World) {
    match world.script.next_int_bounded(22) {
        0..=2 => {
            let script = &mut world.script;
            let player = &mut world.players[script.next_int_bounded(2) as usize];
            let x = player.position[0] + offset(script, 4.0);
            let z = player.position[2] + offset(script, 4.0);
            player.position = [x, 0.0, z];
        }
        3 => {
            let script = &mut world.script;
            let player = &mut world.players[script.next_int_bounded(2) as usize];
            player.spectator = script.next_int_bounded(6) == 0;
        }
        4 => place_owner(world, OWNER_SPREAD),
        5 => {
            let tame = world.script.next_int_bounded(3) != 0;
            world.hunt.den.tame = tame;
            world.hunt.den.owned = tame;
        }
        6 => world.hunt.den.ordered = world.script.next_int_bounded(3) == 0,
        7 => world.body.ground = world.script.next_int_bounded(4) != 0,
        8 => {
            let water = world.script.next_int_bounded(8) == 0;
            world.hunt.den.water = water;
            world.body.in_liquid = water;
        }
        9 => world.hunt.den.leashed = world.script.next_int_bounded(6) == 0,
        10 => {
            let spectator = world.script.next_int_bounded(8) == 0;
            owner_mut(world).spectator = spectator;
        }
        11 => world.hunt.flock.owner_flying = world.script.next_int_bounded(4) == 0,
        12 => world.hunt.flock.owner_wet = world.script.next_int_bounded(5) == 0,
        13 => world.hunt.flock.owner_in_powder_snow = world.script.next_int_bounded(6) == 0,
        14 => world.hunt.flock.shoulder_ready = world.script.next_int_bounded(3) != 0,
        15 => world.hunt.flock.shoulder_accepts = world.script.next_boolean(),
        16 => {
            let index = pig_index(world);
            let [x, _, z] = world.body.position;
            let x = x + offset(&mut world.script, 12.0);
            let z = z + offset(&mut world.script, 12.0);
            world.hunt.flock.pigs[index].position = [x, 0.0, z];
        }
        17 => {
            let index = pig_index(world);
            world.hunt.flock.pigs[index].invisible = world.script.next_int_bounded(4) == 0;
        }
        18 => {
            let index = pig_index(world);
            let at_parrot = world.script.next_boolean();
            let pig = &mut world.hunt.flock.pigs[index];
            pig.look_wanted = if at_parrot {
                world.body.position
            } else {
                [pig.position[0], 0.0, pig.position[2]]
            };
        }
        19 => world.no_action_time = 0,
        20 => place_owner(world, 0.6),
        _ => {}
    }
    let owner = owner_mut(world).position;
    if world.distance_to_sqr(owner) >= OWNER_REACH_SQR {
        place_owner(world, OWNER_SPREAD);
    }
    world.glimpses = world.players.iter().map(Player::glimpse).collect();
}

fn setup(seed: i64) -> World {
    let mut script = LegacyRandom::new(seed);
    let mut body = TestMob::new();
    body.ground = true;
    body.only_stone = true;
    body.movement_speed = f64::from(0.2f32);
    body.flying_speed = f64::from(0.4f32);
    body.eye_height = 0.54;
    body.width = 0.5;
    body.height = 0.9;
    body.set_y_rot(angle(&mut script));
    body.y_head_rot = angle(&mut script);
    body.y_body_rot = angle(&mut script);
    body.x_rot = (script.next_float() - 0.5) * 60.0;
    let mut players: Vec<Player> = (0..2)
        .map(|index| {
            let x = offset(&mut script, 24.0);
            let z = offset(&mut script, 24.0);
            player(20 + index, x, z)
        })
        .collect();
    players.push(player(OWNER, 0.0, 0.0));
    let mut controls = Controls::default();
    controls.movement.style = MoveStyle::Flying {
        max_turn: 10,
        hovers_in_place: false,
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
        hunt: Hunt {
            follow_range: Some(FOLLOW_RANGE),
            flock: Flock {
                flying: true,
                ..Flock::default()
            },
            ..Hunt::default()
        },
        thinking: Default::default(),
    };
    world.hunt.den.tame = true;
    world.hunt.den.owned = true;
    place_owner(&mut world, OWNER_SPREAD);
    for index in 0..PIGS {
        let x = offset(&mut world.script, 12.0);
        let z = offset(&mut world.script, 12.0);
        world.hunt.flock.pigs.push(Flier {
            id: 40 + index,
            position: [x, 0.0, z],
            invisible: false,
            look_wanted: [0.0; 3],
        });
    }
    offset(&mut world.script, 6.0);
    offset(&mut world.script, 6.0);
    world
}

fn selectors() -> Selectors<dyn Goal<World>> {
    let mut selectors: Selectors<dyn Goal<World>> = Selectors::default();
    let goals = &mut selectors.goals;
    goals.add_goal(0, Box::new(FloatGoal::new()));
    goals.add_goal(1, Box::new(LookAtPlayerGoal::new(8.0)));
    goals.add_goal(2, Box::new(SitWhenOrderedToGoal));
    goals.add_goal(2, Box::new(FollowOwnerGoal::new(1.0, 5.0, 1.0)));
    goals.add_goal(2, Box::new(WaterAvoidingRandomFlyingGoal::new(1.0)));
    goals.add_goal(3, Box::new(LandOnOwnersShoulderGoal::default()));
    goals.add_goal(3, Box::new(FollowMobGoal::new(1.0, 3.0, 7.0)));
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
        world.body.old_rotation = [world.body.x_rot, world.body.y_head_rot];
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
            .map(|index| GOALS[index])
            .collect();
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
            bits(mob.yya),
            mob.jumping,
            world.no_action_time,
            mob.no_gravity,
            bits(world.water_malus()),
            running.join(","),
            world.events.join(";"),
        ));
        world.events.clear();
    }
    lines
}

#[test]
fn parrot_goals_match_vanilla() {
    let mut args = vec![TICKS.to_string()];
    args.extend(SEEDS.iter().map(i64::to_string));
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let vanilla = run_java(
        env!("CARGO_MANIFEST_DIR"),
        "tests/ParrotGoalParity.java",
        &args,
        &[],
    );
    let ours: Vec<String> = SEEDS.iter().flat_map(|&seed| ours(seed)).collect();
    compare_lines(&vanilla, &ours);
}
