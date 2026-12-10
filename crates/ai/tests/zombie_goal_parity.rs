use crate::support;

use std::collections::HashSet;

use calcite_ai::{
    BodyRotationControl, CombatView, Combatant, Controlled, Controls, Flag, Goal, HurtByTargetGoal,
    InertGoal, LookAtPlayerGoal, MeleeAttackGoal, NearestAttackableTargetGoal, OcelotAttackGoal,
    Prey, RandomLookAroundGoal, RandomStrollGoal, RemoveBlockGoal, Selectors, Sensing,
    SpearUseGoal, server_ai_step,
};
use calcite_parity::{compare_lines, run_java};
use calcite_random::{LegacyRandom, RandomSource};
use support::world::{Hunt, Player, World};
use support::{TestMob, bits};

const SEEDS: [i64; 4] = [3, 77, 2024, -909];
const TICKS: i32 = 3000;
const GOALS: [&str; 7] = [
    "turtleEgg",
    "lookAtPlayer",
    "lookAround",
    "spear",
    "attack",
    "village",
    "stroll",
];
const OCELOT_GOALS: [&str; 7] = [
    "turtleEgg",
    "lookAtPlayer",
    "lookAround",
    "spear",
    "village",
    "stroll",
    "attack",
];
const TARGETS: [&str; 5] = ["hurtBy", "player", "villager", "golem", "turtle"];
const NO_KINDS: &[&str] = &[];

fn angle(script: &mut LegacyRandom) -> f32 {
    (script.next_float() - 0.5) * 720.0
}

fn offset(script: &mut LegacyRandom, spread: f64) -> f64 {
    (script.next_double() - 0.5) * spread
}

fn change(world: &mut World, armed: bool) {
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
        9 => world.hunt.universal_anger = script.next_int_bounded(4) == 0,
        10 if armed => world.hunt.lance.armed = script.next_int_bounded(5) != 0,
        11 if armed => world.hunt.using = false,
        12 if armed => world.hunt.lance.mounted = script.next_int_bounded(3) == 0,
        13 if armed => world.hunt.lance.slow = !script.next_boolean(),
        _ => {}
    }
    world.glimpses = world.players.iter().map(Player::glimpse).collect();
}

fn setup(seed: i64, armed: bool) -> World {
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
            hunt_navigation: armed,
            lance: support::spear::Lance {
                armed,
                ..Default::default()
            },
            ..Hunt::default()
        },
        thinking: Default::default(),
    }
}

fn never(_target: &Combatant) -> bool {
    false
}

fn selectors(armed: bool, ocelot: bool) -> Selectors<dyn Goal<World>> {
    let mut selectors: Selectors<dyn Goal<World>> = Selectors::default();
    let goals = &mut selectors.goals;
    goals.add_goal(4, Box::new(RemoveBlockGoal::new(1.0, 3, 1.14)));
    goals.add_goal(8, Box::new(LookAtPlayerGoal::new(8.0)));
    goals.add_goal(8, Box::new(RandomLookAroundGoal::default()));
    if armed {
        goals.add_goal(2, Box::new(SpearUseGoal::new(1.0, 1.0, 10.0, 2.0)));
    } else {
        goals.add_goal(
            2,
            Box::new(InertGoal::new("InertGoal", &[Flag::Move, Flag::Look])),
        );
    }
    if !ocelot {
        goals.add_goal(3, Box::new(MeleeAttackGoal::zombie(1.0, false)));
    }
    goals.add_goal(6, Box::new(InertGoal::new("InertGoal", &[Flag::Move])));
    goals.add_goal(7, Box::new(RandomStrollGoal::water_avoiding(1.0)));
    if ocelot {
        goals.add_goal(3, Box::new(OcelotAttackGoal::default()));
    }
    let targets = &mut selectors.targets;
    targets.add_goal(1, Box::new(HurtByTargetGoal::alerting_others(NO_KINDS)));
    targets.add_goal(
        2,
        Box::new(NearestAttackableTargetGoal::new(Prey::Players, true)),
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

fn running(selectors: &Selectors<dyn Goal<World>>, labels: &[&'static str]) -> Vec<&'static str> {
    let goals = (0..selectors.goals.len())
        .filter(|&index| selectors.goals.is_running(index))
        .map(|index| labels[index]);
    let targets = (0..selectors.targets.len())
        .filter(|&index| selectors.targets.is_running(index))
        .map(|index| TARGETS[index]);
    goals.chain(targets).collect()
}

fn ours(seed: i64, armed: bool, ocelot: bool) -> Vec<String> {
    let labels: &[&str] = if ocelot { &OCELOT_GOALS } else { &GOALS };
    let mut world = setup(seed, armed || ocelot);
    world.hunt.lance.armed = armed;
    let mut selectors = selectors(armed, ocelot);
    let mut body = BodyRotationControl::default();
    let mut lines = Vec::new();
    for tick in 0..TICKS {
        change(&mut world, armed);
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
            running(&selectors, labels).join(","),
            world.events.join(";"),
        ));
        world.events.clear();
    }
    lines
}

fn compare(mode: &str) {
    let mut args = vec![mode.to_string(), TICKS.to_string()];
    args.extend(SEEDS.iter().map(i64::to_string));
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let vanilla = run_java(
        env!("CARGO_MANIFEST_DIR"),
        "tests/ZombieGoalParity.java",
        &args,
        &[],
    );
    let ours: Vec<String> = SEEDS
        .iter()
        .flat_map(|&seed| ours(seed, mode == "spear", mode == "ocelot"))
        .collect();
    compare_lines(&vanilla, &ours);
}

#[test]
fn zombie_goals_match_vanilla() {
    compare("plain");
}

#[test]
fn ocelot_attack_matches_vanilla() {
    compare("ocelot");
}

#[test]
fn spear_use_matches_vanilla() {
    compare("spear");
}
