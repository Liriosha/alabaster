use crate::support;

use std::collections::HashSet;

use calcite_ai::{
    BodyRotationControl, ClimbOnTopOfPowderSnowGoal, CombatView, Controlled, Controls, Flag,
    FloatGoal, Goal, HurtByTargetGoal, InertGoal, LeapAtTargetGoal, LookAtPlayerGoal,
    MeleeAttackGoal, NearestAttackableTargetGoal, Prey, RandomLookAroundGoal, RandomStrollGoal,
    Selectors, Sensing, SilverfishMergeWithStoneGoal, SilverfishWakeUpFriendsGoal,
    SpiderAttackGoal, SpiderTargetGoal, notify_hurt, server_ai_step,
};
use calcite_parity::{compare_lines, run_java};
use calcite_random::{LegacyRandom, RandomSource};
use support::world::{Hunt, Placed, Player, World, bits64};
use support::{TestMob, angle, bits, offset};

const SEEDS: [i64; 4] = [5, 61, 2025, -414];
const TICKS: i32 = 2500;
const SILVERFISH_GOALS: [&str; 5] = ["float", "powderSnow", "wakeFriends", "attack", "merge"];
const SILVERFISH_TARGETS: [&str; 2] = ["hurtBy", "player"];
const SPIDER_GOALS: [&str; 7] = [
    "float",
    "avoid",
    "leap",
    "attack",
    "stroll",
    "lookAtPlayer",
    "lookAround",
];
const SPIDER_TARGETS: [&str; 3] = ["hurtBy", "player", "golem"];
const NO_KINDS: &[&str] = &[];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Silverfish,
    Spider,
}

fn common(world: &mut World, roll: i32) -> bool {
    let script = &mut world.script;
    match roll {
        0..=2 => {
            let player = &mut world.players[script.next_int_bounded(2) as usize];
            let x = player.position[0] + offset(script, 4.0);
            let z = player.position[2] + offset(script, 4.0);
            player.position = [x, 0.0, z];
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
        7 => {
            let player = &mut world.players[script.next_int_bounded(2) as usize];
            player.creative = script.next_int_bounded(5) == 0;
        }
        8 => world.hunt.peaceful = script.next_int_bounded(8) == 0,
        _ => return false,
    }
    true
}

fn hurt_by(world: &mut World) {
    let id = world.players[world.script.next_int_bounded(2) as usize].id;
    world.hunt.last_hurt_by = Some((id, world.tick_count));
}

fn silverfish_change(world: &mut World, roll: i32) {
    match roll {
        6 => {
            hurt_by(world);
            world.hunt.look_for_friends = notify_hurt(world.hunt.look_for_friends);
        }
        9 => world.hunt.no_griefing = world.script.next_int_bounded(3) == 0,
        10 | 11 => {
            let [x, _, z] = world.body.position;
            let x = (x + offset(&mut world.script, 16.0)).floor() as i32;
            let y = world.script.next_int_bounded(3) - 1;
            let z = (z + offset(&mut world.script, 16.0)).floor() as i32;
            world.hunt.blocks.insert([x, y, z], Placed::Infested);
            world.body.solids.insert([x, y, z], true);
        }
        12 => world.hunt.look_for_friends = notify_hurt(world.hunt.look_for_friends),
        _ => {}
    }
}

fn spider_change(world: &mut World, roll: i32) {
    let script = &mut world.script;
    match roll {
        6 => hurt_by(world),
        9 => world.hunt.light = script.next_float(),
        10 => world.hunt.vehicle = script.next_int_bounded(4) == 0,
        11 => world.body.ground = script.next_int_bounded(3) != 0,
        12 => {
            let x = offset(script, 1.0);
            let y = offset(script, 1.0);
            let z = offset(script, 1.0);
            world.hunt.delta = [x, y, z];
        }
        _ => {}
    }
}

fn change(world: &mut World, kind: Kind) {
    let roll = world.script.next_int_bounded(20);
    if !common(world, roll) {
        match kind {
            Kind::Silverfish => silverfish_change(world, roll),
            Kind::Spider => spider_change(world, roll),
        }
    }
    world.glimpses = world.players.iter().map(Player::glimpse).collect();
}

fn setup(seed: i64, kind: Kind) -> World {
    let mut script = LegacyRandom::new(seed);
    let mut body = TestMob::new();
    body.ground = true;
    body.only_stone = true;
    let (speed, eye, width, spread) = match kind {
        Kind::Silverfish => (0.25, 0.13, 0.4, 24.0),
        Kind::Spider => (0.3, 0.65, 1.4, 12.0),
    };
    body.movement_speed = speed;
    body.eye_height = eye;
    body.width = width;
    body.set_y_rot(angle(&mut script));
    body.y_head_rot = angle(&mut script);
    body.y_body_rot = angle(&mut script);
    let players = (0..2)
        .map(|index| {
            let x = offset(&mut script, spread);
            let z = offset(&mut script, spread);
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
        hunt: Hunt::default(),
        thinking: Default::default(),
    }
}

fn selectors(kind: Kind) -> Selectors<dyn Goal<World>> {
    let mut selectors: Selectors<dyn Goal<World>> = Selectors::default();
    let goals = &mut selectors.goals;
    let targets = &mut selectors.targets;
    match kind {
        Kind::Silverfish => {
            goals.add_goal(1, Box::new(FloatGoal::new()));
            goals.add_goal(1, Box::new(ClimbOnTopOfPowderSnowGoal));
            goals.add_goal(3, Box::new(SilverfishWakeUpFriendsGoal));
            goals.add_goal(4, Box::new(MeleeAttackGoal::new(1.0, false)));
            goals.add_goal(5, Box::new(SilverfishMergeWithStoneGoal::default()));
            targets.add_goal(1, Box::new(HurtByTargetGoal::alerting_others(NO_KINDS)));
            targets.add_goal(
                2,
                Box::new(NearestAttackableTargetGoal::new(Prey::Players, true)),
            );
        }
        Kind::Spider => {
            goals.add_goal(1, Box::new(FloatGoal::new()));
            goals.add_goal(2, Box::new(InertGoal::new("InertGoal", &[Flag::Move])));
            goals.add_goal(3, Box::new(LeapAtTargetGoal::new(0.4)));
            goals.add_goal(4, Box::new(SpiderAttackGoal::default()));
            goals.add_goal(5, Box::new(RandomStrollGoal::water_avoiding(0.8)));
            goals.add_goal(6, Box::new(LookAtPlayerGoal::new(8.0)));
            goals.add_goal(6, Box::new(RandomLookAroundGoal::default()));
            targets.add_goal(1, Box::new(HurtByTargetGoal::new()));
            targets.add_goal(
                2,
                Box::new(SpiderTargetGoal::new(NearestAttackableTargetGoal::new(
                    Prey::Players,
                    true,
                ))),
            );
            targets.add_goal(
                3,
                Box::new(SpiderTargetGoal::new(NearestAttackableTargetGoal::new(
                    Prey::Kinds(NO_KINDS),
                    true,
                ))),
            );
        }
    }
    selectors
}

fn running(selectors: &Selectors<dyn Goal<World>>, kind: Kind) -> Vec<&'static str> {
    let (goal_labels, target_labels): (&[&str], &[&str]) = match kind {
        Kind::Silverfish => (&SILVERFISH_GOALS, &SILVERFISH_TARGETS),
        Kind::Spider => (&SPIDER_GOALS, &SPIDER_TARGETS),
    };
    let goals = (0..selectors.goals.len())
        .filter(|&index| selectors.goals.is_running(index))
        .map(|index| goal_labels[index]);
    let targets = (0..selectors.targets.len())
        .filter(|&index| selectors.targets.is_running(index))
        .map(|index| target_labels[index]);
    goals.chain(targets).collect()
}

fn ours(seed: i64, kind: Kind) -> Vec<String> {
    let mut world = setup(seed, kind);
    let mut selectors = selectors(kind);
    let mut body = BodyRotationControl::default();
    let mut lines = Vec::new();
    for tick in 0..TICKS {
        change(&mut world, kind);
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
        let motion = match kind {
            Kind::Silverfish => String::new(),
            Kind::Spider => {
                let [x, y, z] = world.hunt.delta;
                format!(" {} {} {}", bits64(x), bits64(y), bits64(z))
            }
        };
        let mob = &world.body;
        lines.push(format!(
            "{seed} {tick} {} {} {} {} {} {} {} {} {} {}{motion} {} | {}",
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
            running(&selectors, kind).join(","),
            world.events.join(";"),
        ));
        world.events.clear();
    }
    lines
}

#[test]
fn arthropod_goals_match_vanilla() {
    let mut args = vec![TICKS.to_string()];
    for kind in ["silverfish", "spider"] {
        args.extend(SEEDS.iter().map(|seed| format!("{kind}:{seed}")));
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let vanilla = run_java(
        env!("CARGO_MANIFEST_DIR"),
        "tests/ArthropodGoalParity.java",
        &args,
        &[],
    );
    let ours: Vec<String> = [Kind::Silverfish, Kind::Spider]
        .into_iter()
        .flat_map(|kind| SEEDS.iter().flat_map(move |&seed| ours(seed, kind)))
        .collect();
    compare_lines(&vanilla, &ours);
}
