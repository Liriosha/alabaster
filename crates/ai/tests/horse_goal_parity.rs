use crate::support;

use std::collections::{HashMap, HashSet};

use calcite_ai::{
    BodyRotationControl, Controlled, Controls, Goal, Hops, LookAtPlayerGoal, Passenger,
    RandomLookAroundGoal, RandomStandGoal, RandomStrollGoal, RunAroundLikeCrazyGoal, Selectors,
    Sensing, UseItemGoal, server_ai_step,
};
use calcite_parity::{compare_lines, run_java};
use calcite_random::{LegacyRandom, RandomSource};
use support::horse::{MILK, REAPPEARED, STAND_INTERVAL};
use support::world::{Hunt, Player, World};
use support::{TestMob, angle, bits, offset};

const SEEDS: [i64; 4] = [12, 404, 7070, -9119];
const TICKS: i32 = 3000;
const GOALS: [&str; 7] = [
    "drink",
    "drinkQuietly",
    "crazy",
    "stroll",
    "lookAtPlayer",
    "lookAround",
    "stand",
];
const FOLLOW_RANGE: f64 = 16.0;

fn shift(position: [f64; 3], script: &mut LegacyRandom, spread: f64) -> [f64; 3] {
    let [x, _, z] = position;
    let x = x + offset(script, spread);
    let z = z + offset(script, spread);
    [x, 0.0, z]
}

fn change(world: &mut World) {
    let script = &mut world.script;
    let stable = &mut world.hunt.stable;
    match script.next_int_bounded(24) {
        0 => stable.tamed = script.next_int_bounded(4) == 0,
        1 | 2 => {
            stable.passenger = match script.next_int_bounded(3) {
                0 => None,
                1 => Some(Passenger::Player(20)),
                _ => Some(Passenger::Other),
            }
        }
        3 => stable.mob_controlled = script.next_int_bounded(4) == 0,
        4 => stable.temper = script.next_int_bounded(101),
        5 => stable.immobile = script.next_int_bounded(3) == 0,
        6 => stable.stand_sound = script.next_int_bounded(2) == 0,
        7 => stable.drink = script.next_int_bounded(3) == 0,
        8 => stable.drink_quietly = script.next_int_bounded(3) == 0,
        9 => world.hunt.using = false,
        10 => {
            let player = &mut world.players[script.next_int_bounded(2) as usize];
            player.position = shift(player.position, script, 5.0);
        }
        11 => world.no_action_time = 0,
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
    body.eye_height = 1.52;
    body.width = 1.3964844;
    body.height = 1.6;
    body.set_y_rot(angle(&mut script));
    body.y_head_rot = angle(&mut script);
    body.y_body_rot = angle(&mut script);
    offset(&mut script, 12.0);
    offset(&mut script, 12.0);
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
            ..Hunt::default()
        },
        thinking: Default::default(),
    }
}

fn drinks(world: &World) -> bool {
    world.hunt.stable.drink
}

fn drinks_quietly(world: &World) -> bool {
    world.hunt.stable.drink_quietly
}

fn selectors() -> Selectors<dyn Goal<World>> {
    let mut selectors: Selectors<dyn Goal<World>> = Selectors::default();
    let goals = &mut selectors.goals;
    goals.add_goal(
        0,
        Box::new(UseItemGoal::new(MILK, Some(REAPPEARED), drinks)),
    );
    goals.add_goal(
        0,
        Box::new(UseItemGoal::<_, &str, _>::new(MILK, None, drinks_quietly)),
    );
    goals.add_goal(1, Box::new(RunAroundLikeCrazyGoal::new(1.2)));
    goals.add_goal(6, Box::new(RandomStrollGoal::water_avoiding(0.7)));
    goals.add_goal(7, Box::new(LookAtPlayerGoal::new(6.0)));
    goals.add_goal(8, Box::new(RandomLookAroundGoal::default()));
    goals.add_goal(9, Box::new(RandomStandGoal::new(STAND_INTERVAL)));
    selectors
}

fn running(selectors: &Selectors<dyn Goal<World>>) -> Vec<&'static str> {
    (0..selectors.goals.len())
        .filter(|&index| selectors.goals.is_running(index))
        .map(|index| GOALS[index])
        .collect()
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
            world.body.position = shift(world.body.position, &mut world.script, 0.3);
        }
        world.body.mob_passenger = world.hunt.stable.passenger == Some(Passenger::Other);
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
            world.hunt.stable.tamed,
            world.hunt.stable.temper,
            running(&selectors).join(","),
            world.events.join(";"),
        ));
        world.events.clear();
    }
    lines
}

#[test]
fn horse_and_item_goals_match_vanilla() {
    let mut args = vec![TICKS.to_string()];
    args.extend(SEEDS.iter().map(i64::to_string));
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let vanilla = run_java(
        env!("CARGO_MANIFEST_DIR"),
        "tests/HorseGoalParity.java",
        &args,
        &[],
    );
    let ours: Vec<String> = SEEDS.iter().flat_map(|&seed| ours(seed)).collect();
    compare_lines(&vanilla, &ours);
}
