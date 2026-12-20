use crate::support;

use calcite_ai::{BodyRotationControl, Controlled, Controls, MoveStyle, TurtleSteering};
use calcite_parity::{compare_lines, run_java};
use calcite_random::{LegacyRandom, RandomSource};
use support::world::bits64;
use support::{TestMob, angle, bits, offset};

const SEEDS: [i64; 4] = [5, 66, 3131, -404];
const TICKS: i32 = 3000;

fn steering(controls: &mut Controls) -> &mut TurtleSteering {
    match &mut controls.movement.style {
        MoveStyle::Turtle(steering) => steering,
        _ => unreachable!("the turtle test always steers like a turtle"),
    }
}

fn change(script: &mut LegacyRandom, mob: &mut TestMob, controls: &mut Controls) {
    let [x, y, z] = mob.position;
    match script.next_int_bounded(14) {
        0 => {
            let wanted = [
                x + offset(script, 16.0),
                mob.eye_y() + offset(script, 4.0),
                z + offset(script, 16.0),
            ];
            controls.look.set_look_at(mob, wanted);
        }
        1..=3 => {
            let wanted = [
                x + offset(script, 10.0),
                y + offset(script, 6.0),
                z + offset(script, 10.0),
            ];
            let speed = 0.5 + script.next_double();
            controls.movement.set_wanted_position(wanted, speed);
        }
        4 => mob.navigating = script.next_int_bounded(4) != 0,
        5 => mob.ground = script.next_boolean(),
        6 => mob.water = script.next_int_bounded(3) != 0,
        7 => {
            let home = [
                script.next_int_bounded(49) - 24,
                script.next_int_bounded(9) - 4,
                script.next_int_bounded(49) - 24,
            ];
            steering(controls).home = home;
        }
        8 => steering(controls).baby = script.next_int_bounded(3) == 0,
        9 => mob.delta = [0.0; 3],
        10 => controls.movement.set_wait(),
        11 => mob.set_speed(script.next_float()),
        12 => controls.movement.set_wanted_position([x, y, z], 1.0),
        _ => {}
    }
}

fn ours(seed: i64) -> Vec<String> {
    let mut script = LegacyRandom::new(seed);
    let mut mob = TestMob::new();
    mob.eye_height = 0.2;
    mob.width = 1.2;
    mob.height = 0.4;
    let mut controls = Controls::default();
    controls.movement.style = MoveStyle::Turtle(TurtleSteering::default());
    let mut body = BodyRotationControl::default();
    mob.set_y_rot(angle(&mut script));
    mob.y_head_rot = angle(&mut script);
    mob.y_body_rot = angle(&mut script);
    let mut lines = Vec::new();
    for tick in 0..TICKS {
        mob.old = mob.position;
        change(&mut script, &mut mob, &mut controls);
        let navigating = mob.navigating;
        controls.tick(&mut mob, navigating);
        let [mut x, mut y, mut z] = mob.position;
        if script.next_int_bounded(3) != 0 {
            x += offset(&mut script, 0.4);
            z += offset(&mut script, 0.4);
        }
        y += offset(&mut script, 0.3);
        mob.position = [x, y, z];
        body.tick(&mut mob);
        let [dx, dy, dz] = mob.delta;
        lines.push(format!(
            "{seed} {tick} {} {} {} {} {} {} {} {} {} {} {} {}",
            bits(mob.y_rot),
            bits(mob.x_rot),
            bits(mob.y_head_rot),
            bits(mob.y_body_rot),
            bits(mob.speed),
            bits(mob.zza),
            bits(mob.xxa),
            mob.jumping,
            controls.movement.has_wanted(),
            bits64(dx),
            bits64(dy),
            bits64(dz),
        ));
    }
    lines
}

#[test]
fn turtle_move_control_matches_vanilla() {
    let mut args = vec![TICKS.to_string()];
    args.extend(SEEDS.iter().map(i64::to_string));
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let vanilla = run_java(
        env!("CARGO_MANIFEST_DIR"),
        "tests/TurtleControlParity.java",
        &args,
        &[],
    );
    let ours: Vec<String> = SEEDS.iter().flat_map(|&seed| ours(seed)).collect();
    compare_lines(&vanilla, &ours);
}
