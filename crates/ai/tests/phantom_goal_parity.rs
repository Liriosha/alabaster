use crate::support;

use std::collections::HashSet;

use calcite_ai::{
    CombatView, Controlled, Controls, Goal, LookStyle, MoveStyle, PHANTOM_START_SPEED,
    PhantomAttackPlayerTargetGoal, PhantomAttackStrategyGoal, PhantomCircleAroundAnchorGoal,
    PhantomPhase, PhantomSweepAttackGoal, Selectors, Sensing, server_ai_step,
};
use calcite_parity::{compare_lines, run_java};
use calcite_random::{LegacyRandom, RandomSource};
use support::world::{Hunt, Player, World, bits64};
use support::{TestMob, angle, bits, offset};

const SEEDS: [i64; 4] = [6, 83, 2090, -276];
const TICKS: i32 = 3000;
const GOALS: [&str; 3] = ["strategy", "sweep", "circle"];
const TARGETS: [&str; 1] = ["player"];
const START_HEIGHT: f64 = 20.0;
const LEDGE: f64 = 3.0;
const FAR_SQR: f64 = 196.0;
const RETURN_SPREAD: f64 = 16.0;
const STEP_SPREAD: f64 = 2.0;
const WIDTH: f32 = 0.9;
const HEIGHT: f32 = 0.5;
const EYE_HEIGHT: f32 = 0.175;

fn player(id: i32, position: [f64; 3]) -> Player {
    Player {
        id,
        position,
        rotation: [0.0; 2],
        spectator: false,
        alive: true,
        visibility: 1.0,
        hands: [0, 0],
        creative: false,
    }
}

fn change(world: &mut World) {
    world.hunt.collision = false;
    world.hunt.hurt_recently = false;
    let script = &mut world.script;
    match script.next_int_bounded(16) {
        0 | 1 => {
            let own = world.body.position;
            let player = &mut world.players[script.next_int_bounded(2) as usize];
            let dx = player.position[0] - own[0];
            let dz = player.position[2] - own[2];
            let far = dx * dx + dz * dz > FAR_SQR;
            let spread = if far { RETURN_SPREAD } else { STEP_SPREAD };
            let base = if far { own } else { player.position };
            let x = base[0] + offset(script, spread);
            let y = if script.next_int_bounded(3) == 0 {
                LEDGE
            } else {
                0.0
            };
            let z = base[2] + offset(script, spread);
            player.position = [x, y, z];
        }
        4 => {
            let player = &mut world.players[script.next_int_bounded(2) as usize];
            player.spectator = script.next_int_bounded(6) == 0;
        }
        5 => {
            let player = &mut world.players[script.next_int_bounded(2) as usize];
            player.creative = script.next_int_bounded(5) == 0;
        }
        6 => world.hunt.peaceful = script.next_int_bounded(8) == 0,
        7 => world.hunt.collision = script.next_int_bounded(6) == 0,
        8 => world.hunt.hurt_recently = script.next_int_bounded(6) == 0,
        9 => world.hunt.night.cat = script.next_int_bounded(8) == 0,
        10 => {
            let player = &mut world.players[script.next_int_bounded(2) as usize];
            player.visibility = if script.next_boolean() { 1.0 } else { 0.3 };
        }
        _ => {}
    }
    world.glimpses = world.players.iter().map(Player::glimpse).collect();
}

fn setup(seed: i64) -> World {
    let mut script = LegacyRandom::new(seed);
    let mut body = TestMob::new();
    body.only_stone = true;
    body.position = [0.5, START_HEIGHT, 0.5];
    body.width = WIDTH;
    body.height = HEIGHT;
    body.eye_height = EYE_HEIGHT;
    body.set_y_rot(angle(&mut script));
    let players = (0..2)
        .map(|index| {
            let x = offset(&mut script, 20.0);
            let z = offset(&mut script, 20.0);
            player(20 + index, [x, 0.0, z])
        })
        .collect();
    let mut controls = Controls::default();
    controls.movement.style = MoveStyle::Phantom {
        speed: PHANTOM_START_SPEED,
    };
    controls.look.style = LookStyle::Still;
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
        hops: Default::default(),
        garden: false,
        placed: Default::default(),
        lava: false,
        in_lava: false,
        hunt: Hunt::default(),
        thinking: Default::default(),
    }
}

fn selectors() -> Selectors<dyn Goal<World>> {
    let mut selectors: Selectors<dyn Goal<World>> = Selectors::default();
    let goals = &mut selectors.goals;
    goals.add_goal(1, Box::new(PhantomAttackStrategyGoal::default()));
    goals.add_goal(2, Box::new(PhantomSweepAttackGoal::default()));
    goals.add_goal(3, Box::new(PhantomCircleAroundAnchorGoal::default()));
    selectors
        .targets
        .add_goal(1, Box::new(PhantomAttackPlayerTargetGoal::default()));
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
    let mut lines = Vec::new();
    for tick in 0..TICKS {
        change(&mut world);
        world.hunt.game_time += 1;
        world.tick_count += 1;
        world.body.old = world.body.position;
        server_ai_step(&mut selectors, &mut world);
        let delta = world.body.delta;
        let position = [0, 1, 2].map(|axis| world.body.position[axis] + delta[axis]);
        world.body.position = position;
        let mob = &world.body;
        let night = &world.hunt.night;
        let phase = match night.phase {
            PhantomPhase::Circle => "CIRCLE",
            PhantomPhase::Swoop => "SWOOP",
        };
        let anchor = night
            .anchor
            .map_or("none".to_owned(), |[x, y, z]| format!("{x} {y} {z}"));
        lines.push(format!(
            "{seed} {tick} {} {} {} {} {} {} {} {} {} {phase} {anchor} {} {} {} {} {} | {}",
            bits(mob.y_rot),
            bits(mob.x_rot),
            bits(mob.y_body_rot),
            bits64(delta[0]),
            bits64(delta[1]),
            bits64(delta[2]),
            bits64(position[0]),
            bits64(position[1]),
            bits64(position[2]),
            bits64(night.move_target[0]),
            bits64(night.move_target[1]),
            bits64(night.move_target[2]),
            world.target().unwrap_or(-1),
            running(&selectors).join(","),
            world.events.join(";"),
        ));
        world.events.clear();
    }
    lines
}

#[test]
fn phantom_goals_match_vanilla() {
    let mut args = vec![TICKS.to_string()];
    args.extend(SEEDS.iter().map(i64::to_string));
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let vanilla = run_java(
        env!("CARGO_MANIFEST_DIR"),
        "tests/PhantomGoalParity.java",
        &args,
        &[],
    );
    let ours: Vec<String> = SEEDS.iter().flat_map(|&seed| ours(seed)).collect();
    compare_lines(&vanilla, &ours);
}
