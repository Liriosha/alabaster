use crate::support;

use std::collections::{HashMap, HashSet};

use calcite_ai::{
    BodyRotationControl, CombatView, Controlled, Controls, Goal, Hops, LookAtPlayerGoal,
    MoveTowardsTargetGoal, NearestAttackableTargetGoal, Prey, RandomLookAroundGoal,
    RandomStrollGoal, RangedAttackGoal, Selectors, Sensing, server_ai_step,
};
use calcite_parity::{compare_lines, run_java};
use calcite_random::{LegacyRandom, RandomSource};
use support::snow::{ENEMY, Monster};
use support::world::{Hunt, Player, World};
use support::{TestMob, angle, bits, offset};

const SEEDS: [i64; 4] = [9, 202, 5151, -3003];
const TICKS: i32 = 3000;
const GOALS: [&str; 4] = ["ranged", "stroll", "lookAtPlayer", "lookAround"];
const SHARED_GOALS: [&str; 5] = [
    "towards",
    "interact",
    "stroll",
    "interactRarely",
    "lookAround",
];
const TARGETS: [&str; 1] = ["enemy"];
const MONSTERS: i32 = 3;
const DECOYS: i32 = 2;
const FOLLOW_RANGE: f64 = 16.0;

fn shift(position: [f64; 3], script: &mut LegacyRandom, spread: f64) -> [f64; 3] {
    let [x, _, z] = position;
    let x = x + offset(script, spread);
    let z = z + offset(script, spread);
    [x, 0.0, z]
}

fn change(world: &mut World) {
    let script = &mut world.script;
    match script.next_int_bounded(20) {
        0..=2 => {
            let monster = &mut world.hunt.monsters[script.next_int_bounded(MONSTERS) as usize];
            monster.position = shift(monster.position, script, 6.0);
        }
        3 => {
            let monster = &mut world.hunt.monsters[script.next_int_bounded(MONSTERS) as usize];
            monster.alive = script.next_int_bounded(5) != 0;
        }
        4 => {
            let monster = &mut world.hunt.monsters[script.next_int_bounded(MONSTERS) as usize];
            monster.invisible = script.next_int_bounded(4) == 0;
        }
        5 => {
            let monster = &mut world.hunt.monsters[script.next_int_bounded(MONSTERS) as usize];
            monster.crouching = script.next_int_bounded(4) == 0;
        }
        6 => {
            let player = &mut world.players[script.next_int_bounded(2) as usize];
            player.position = shift(player.position, script, 5.0);
        }
        7 => {
            let decoy =
                &mut world.hunt.monsters[(MONSTERS + script.next_int_bounded(DECOYS)) as usize];
            decoy.position = shift(decoy.position, script, 6.0);
        }
        8 => world.hunt.target = None,
        9 => world.no_action_time = 0,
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
    body.eye_height = 1.7;
    body.width = 0.7;
    body.height = 1.9;
    body.set_y_rot(angle(&mut script));
    body.y_head_rot = angle(&mut script);
    body.y_body_rot = angle(&mut script);
    let mut monsters: Vec<Monster> = (0..MONSTERS)
        .map(|index| {
            let x = offset(&mut script, 24.0);
            let z = offset(&mut script, 24.0);
            Monster::zombie(30 + index, [x, 0.0, z])
        })
        .collect();
    for index in 0..DECOYS {
        let x = offset(&mut script, 12.0);
        let z = offset(&mut script, 12.0);
        monsters.push(Monster::pig(40 + index, [x, 0.0, z]));
    }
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
            snowballs: true,
            ..Hunt::default()
        },
        thinking: Default::default(),
    }
}

fn selectors(shared: bool) -> Selectors<dyn Goal<World>> {
    let mut selectors: Selectors<dyn Goal<World>> = Selectors::default();
    let goals = &mut selectors.goals;
    if shared {
        goals.add_goal(1, Box::new(MoveTowardsTargetGoal::new(0.9, 8.0)));
        goals.add_goal(2, Box::new(LookAtPlayerGoal::interact(5.0, 0.3)));
        goals.add_goal(
            3,
            Box::new(RandomStrollGoal::water_avoiding_with(1.0, 1.0000001e-5)),
        );
        goals.add_goal(4, Box::new(LookAtPlayerGoal::interact(9.0, 0.02)));
    } else {
        goals.add_goal(1, Box::new(RangedAttackGoal::new(1.25, 20, 10.0)));
        goals.add_goal(
            2,
            Box::new(RandomStrollGoal::water_avoiding_with(1.0, 1.0000001e-5)),
        );
        goals.add_goal(3, Box::new(LookAtPlayerGoal::new(6.0)));
    }
    goals.add_goal(5, Box::new(RandomLookAroundGoal::default()));
    selectors.targets.add_goal(
        1,
        Box::new(NearestAttackableTargetGoal::with(
            Prey::Class(ENEMY),
            10,
            true,
            None,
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

fn ours(seed: i64, shared: bool) -> Vec<String> {
    let labels: &[&str] = if shared { &SHARED_GOALS } else { &GOALS };
    let mut world = setup(seed);
    let mut selectors = selectors(shared);
    let mut body = BodyRotationControl::default();
    let mut lines = Vec::new();
    for tick in 0..TICKS {
        change(&mut world);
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
        "tests/SnowGolemGoalParity.java",
        &args,
        &[],
    );
    let ours: Vec<String> = SEEDS
        .iter()
        .flat_map(|&seed| ours(seed, mode == "shared"))
        .collect();
    compare_lines(&vanilla, &ours);
}

#[test]
fn snow_golem_goals_match_vanilla() {
    compare("snow");
}

#[test]
fn move_towards_target_and_interact_match_vanilla() {
    compare("shared");
}
