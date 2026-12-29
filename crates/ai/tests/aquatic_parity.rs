use crate::support;

use calcite_ai::{
    Controlled, Controls, Goal, Selectors, Sensing, SquidFleeGoal, SquidMotion,
    SquidRandomMovementGoal, Surroundings, server_ai_step,
};
use calcite_parity::{compare_lines, run_java};
use calcite_random::{LegacyRandom, RandomSource};
use support::sea::Sea;
use support::world::bits64;
use support::{TestMob, bits};

const SEEDS: [i64; 4] = [3, 77, 2024, -905];
const TICKS: i32 = 3000;
const SQUID: [&str; 2] = ["move", "flee"];
const IDLE_MOTION: f64 = 0.003;
const INPUT_DECAY: f32 = 0.98;
const GRAVITY: f64 = 0.08;
const VERTICAL_DRAG: f32 = 0.98;
const AIR_DRAG_MODIFIER: f32 = 1.0;
const PULSE_EVENT: &str = "event 19";

fn offset(script: &mut LegacyRandom, spread: f64) -> f64 {
    (script.next_double() - 0.5) * spread
}

fn angle(script: &mut LegacyRandom) -> f32 {
    (script.next_float() - 0.5) * 720.0
}

fn vector(vector: [f64; 3]) -> String {
    vector.map(bits64).join(" ")
}

fn change(sea: &mut Sea) {
    let script = &mut sea.script;
    match script.next_int_bounded(12) {
        0 => sea.in_water = script.next_int_bounded(4) != 0,
        1 => sea.hurt_by = script.next_boolean(),
        2 => {
            let [x, y, z] = sea.body.position;
            let x = x + offset(script, 24.0);
            let y = y + offset(script, 8.0);
            sea.attacker = [x, y, z + offset(script, 24.0)];
        }
        3 => {
            sea.levitation = if script.next_int_bounded(3) == 0 {
                Some(script.next_int_bounded(3))
            } else {
                None
            }
        }
        4 => {
            let x = offset(script, 0.4);
            let y = offset(script, 0.4);
            sea.delta = [x, y, offset(script, 0.4)];
        }
        5 => {
            sea.no_action_time = if script.next_int_bounded(3) == 0 {
                150
            } else {
                0
            }
        }
        6 => {
            let x = offset(script, 16.0);
            let y = 1.0 + script.next_double() * 4.0;
            sea.body.position = [x, y, offset(script, 16.0)];
        }
        7 => sea.alive = script.next_int_bounded(10) != 0,
        _ => {}
    }
}

fn setup(seed: i64) -> Sea {
    let mut script = LegacyRandom::new(seed);
    let mut body = TestMob::new();
    body.position = [0.5, 3.0, 0.5];
    body.set_y_rot(angle(&mut script));
    body.y_head_rot = angle(&mut script);
    body.y_body_rot = angle(&mut script);
    let motion = SquidMotion {
        tentacle_speed: 0.1 + script.next_float() * 0.1,
        ..SquidMotion::default()
    };
    let x = offset(&mut script, 20.0);
    let attacker = [x, 3.0, offset(&mut script, 20.0)];
    Sea {
        id: 7,
        tick_count: 0,
        no_action_time: 0,
        body,
        controls: Controls::default(),
        sensing: Sensing::default(),
        random: LegacyRandom::new(seed + 1),
        script,
        motion,
        in_water: true,
        alive: true,
        levitation: None,
        hurt_by: false,
        attacker,
        delta: [0.0; 3],
    }
}

fn settle(value: f64) -> f64 {
    if value.abs() < IDLE_MOTION {
        0.0
    } else {
        value
    }
}

fn ai_step(sea: &mut Sea, selectors: &mut Selectors<dyn Goal<Sea>>) -> bool {
    sea.delta = sea.delta.map(settle);
    sea.body.xxa *= INPUT_DECAY;
    sea.body.zza *= INPUT_DECAY;
    if sea.alive {
        server_ai_step(selectors, sea);
    } else {
        sea.body.jumping = false;
        sea.body.xxa = 0.0;
        sea.body.zza = 0.0;
    }
    let [x, y, z] = sea.body.position;
    sea.body.position = [x + sea.delta[0], y + sea.delta[1], z + sea.delta[2]];
    let air_drag = (1.0 - (1.0 - VERTICAL_DRAG) * AIR_DRAG_MODIFIER).clamp(0.0, 1.0);
    let around = Surroundings {
        in_water: sea.in_water,
        levitation: sea.levitation,
        gravity: GRAVITY,
        air_drag,
    };
    let mut y_body_rot = sea.body.y_body_rot;
    let stroke = sea
        .motion
        .step(&mut sea.random, &around, &mut sea.delta, &mut y_body_rot);
    sea.body.y_body_rot = y_body_rot;
    if let Some(y_rot) = stroke.y_rot {
        sea.body.set_y_rot(y_rot);
    }
    stroke.pulsed
}

fn ours(seed: i64) -> Vec<String> {
    let mut sea = setup(seed);
    let mut selectors: Selectors<dyn Goal<Sea>> = Selectors::default();
    selectors
        .goals
        .add_goal(0, Box::new(SquidRandomMovementGoal));
    selectors
        .goals
        .add_goal(1, Box::new(SquidFleeGoal::default()));
    let mut lines = Vec::new();
    for tick in 0..TICKS {
        change(&mut sea);
        sea.tick_count += 1;
        let pulsed = ai_step(&mut sea, &mut selectors);
        let running: Vec<&str> = (0..selectors.goals.len())
            .filter(|&index| selectors.goals.is_running(index))
            .map(|index| SQUID[index])
            .collect();
        let mob = &sea.body;
        lines.push(format!(
            "{seed} {tick} {} {} {} {} | {} | {} | {} | {} {} {} {} {} | {}",
            bits(mob.y_rot),
            bits(mob.x_rot),
            bits(mob.y_head_rot),
            bits(mob.y_body_rot),
            vector(sea.delta),
            vector(mob.position),
            vector(sea.motion.movement_vector),
            bits(sea.motion.tentacle_movement),
            bits(sea.motion.tentacle_speed),
            bits(sea.motion.x_body_rot),
            sea.no_action_time,
            running.join(","),
            if pulsed { PULSE_EVENT } else { "" },
        ));
    }
    lines
}

#[test]
fn squid_matches_vanilla() {
    let mut args = vec!["squid".to_owned(), TICKS.to_string()];
    args.extend(SEEDS.iter().map(i64::to_string));
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let vanilla = run_java(
        env!("CARGO_MANIFEST_DIR"),
        "tests/AquaticParity.java",
        &args,
        &[],
    );
    let ours: Vec<String> = SEEDS.iter().flat_map(|&seed| ours(seed)).collect();
    compare_lines(&vanilla, &ours);
}
