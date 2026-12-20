use crate::support;

use std::collections::HashSet;

use calcite_ai::{
    BodyRotationControl, CombatView, Controlled, Controls, FloatGoal, FollowParentGoal, Goal,
    LookAtPlayerGoal, MeleeAttackGoal, NearestAttackableTargetGoal, PanicGoal,
    PolarBearAttackPlayersGoal, PolarBearFoxTargetGoal, PolarBearHurtByTargetGoal, Prey,
    RandomLookAroundGoal, RandomStrollGoal, ResetUniversalAngerTargetGoal, Selectors, Sensing,
    server_ai_step,
};
use calcite_parity::{compare_lines, run_java};
use calcite_random::{LegacyRandom, RandomSource};
use support::world::{Hunt, Pig, Player, World};
use support::{TestMob, angle, bits, offset};

const SEEDS: [i64; 4] = [3, 58, 2044, -907];
const TICKS: i32 = 3000;
const GOALS: [&str; 7] = [
    "float",
    "melee",
    "panic",
    "followParent",
    "stroll",
    "lookAtPlayer",
    "lookAround",
];
const TARGETS: [&str; 5] = ["hurtBy", "defendCubs", "angry", "fox", "reset"];
const CUB_AGE: i32 = -24000;
const FOLLOW_RANGE: f64 = 20.0;
const ATTACK_SPEED: f64 = 1.25;
const PANIC_SPEED: f64 = 2.0;
const FOLLOW_SPEED: f64 = 1.25;
const STROLL_SPEED: f64 = 1.0;
const LOOK_DISTANCE: f32 = 6.0;
const ANGER_INTERVAL: i32 = 10;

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

fn change(world: &mut World) {
    let script = &mut world.script;
    match script.next_int_bounded(20) {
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
            player.creative = script.next_int_bounded(5) == 0;
        }
        5 => {
            let other = &mut world.pigs[script.next_int_bounded(2) as usize];
            let x = other.position[0] + offset(script, 3.0);
            let z = other.position[2] + offset(script, 3.0);
            other.position = [x, 0.0, z];
        }
        6 => {
            let other = &mut world.pigs[script.next_int_bounded(2) as usize];
            other.age = if script.next_boolean() { CUB_AGE } else { 0 };
        }
        7 => {
            world.age = if script.next_int_bounded(3) == 0 {
                CUB_AGE
            } else {
                0
            }
        }
        8 => {
            let culprit = world.players[script.next_int_bounded(2) as usize].id;
            world.hunt.last_hurt_by = Some((culprit, world.tick_count));
        }
        9 => world.hunt.universal_anger = script.next_int_bounded(4) == 0,
        10 => {
            world.hunt.den.anger_end = if script.next_boolean() {
                world.hunt.game_time + i64::from(script.next_int_bounded(200))
            } else {
                -1
            };
            let target = script.next_int_bounded(3);
            world.hunt.den.anger_target = (target != 2).then(|| world.players[target as usize].id);
        }
        11 => world.body.ground = script.next_int_bounded(6) != 0,
        12 => {
            let water = script.next_int_bounded(8) == 0;
            world.hunt.den.water = water;
            world.body.in_liquid = water;
        }
        13 => world.hunt.peaceful = script.next_int_bounded(8) == 0,
        14 => world.panic = script.next_int_bounded(6) == 0,
        _ => {}
    }
    world.glimpses = world.players.iter().map(Player::glimpse).collect();
}

fn setup(seed: i64) -> World {
    let mut script = LegacyRandom::new(seed);
    let mut body = TestMob::new();
    body.ground = true;
    body.only_stone = true;
    body.set_y_rot(angle(&mut script));
    body.y_head_rot = angle(&mut script);
    body.y_body_rot = angle(&mut script);
    let players = (0..2)
        .map(|index| {
            let x = offset(&mut script, 16.0);
            let z = offset(&mut script, 16.0);
            player(20 + index, x, z)
        })
        .collect();
    let pigs = (0..2)
        .map(|index| {
            let x = offset(&mut script, 12.0);
            let z = offset(&mut script, 12.0);
            Pig {
                id: 10 + index,
                position: [x, 0.0, z],
                age: if index == 1 { CUB_AGE } else { 0 },
                in_love: false,
                alive: true,
                panicking: false,
            }
        })
        .collect();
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
    goals.add_goal(0, Box::new(FloatGoal::new()));
    goals.add_goal(
        1,
        Box::new(MeleeAttackGoal::new(ATTACK_SPEED, true).rearing()),
    );
    goals.add_goal(1, Box::new(PanicGoal::new(PANIC_SPEED)));
    goals.add_goal(4, Box::new(FollowParentGoal::new(FOLLOW_SPEED)));
    goals.add_goal(5, Box::new(RandomStrollGoal::new(STROLL_SPEED)));
    goals.add_goal(6, Box::new(LookAtPlayerGoal::new(LOOK_DISTANCE)));
    goals.add_goal(7, Box::new(RandomLookAroundGoal::default()));
    let targets = &mut selectors.targets;
    targets.add_goal(1, Box::new(PolarBearHurtByTargetGoal::default()));
    targets.add_goal(2, Box::new(PolarBearAttackPlayersGoal::default()));
    targets.add_goal(
        3,
        Box::new(NearestAttackableTargetGoal::angry(
            Prey::Players,
            ANGER_INTERVAL,
            true,
        )),
    );
    targets.add_goal(4, Box::new(PolarBearFoxTargetGoal::default()));
    targets.add_goal(5, Box::new(ResetUniversalAngerTargetGoal::new(false)));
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
        let mob = &world.body;
        lines.push(format!(
            "{seed} {tick} {} {} {} {} {} {} {} {} {} {} {} | {}",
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
            running(&selectors).join(","),
            world.events.join(";"),
        ));
        world.events.clear();
    }
    lines
}

#[test]
fn polar_bear_goals_match_vanilla() {
    let mut args = vec![TICKS.to_string()];
    args.extend(SEEDS.iter().map(i64::to_string));
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let vanilla = run_java(
        env!("CARGO_MANIFEST_DIR"),
        "tests/PolarBearGoalParity.java",
        &args,
        &[],
    );
    let ours: Vec<String> = SEEDS.iter().flat_map(|&seed| ours(seed)).collect();
    compare_lines(&vanilla, &ours);
}
