use crate::support;

use calcite_ai::{BodyRotationControl, Controlled, Controls};
use calcite_parity::{compare_lines, run_java};
use calcite_random::{LegacyRandom, RandomSource};
use support::{TestMob, bits};

const SEEDS: [i64; 4] = [3, 77, 2026, -40];
const TICKS: i32 = 3000;

fn angle(script: &mut LegacyRandom) -> f32 {
    (script.next_float() - 0.5) * 720.0
}

fn offset(script: &mut LegacyRandom, spread: f64) -> f64 {
    (script.next_double() - 0.5) * spread
}

fn ours(seed: i64) -> Vec<String> {
    let mut script = LegacyRandom::new(seed);
    let mut mob = TestMob::new();
    let mut controls = Controls::default();
    let mut body = BodyRotationControl::default();
    mob.set_y_rot(angle(&mut script));
    mob.y_head_rot = angle(&mut script);
    mob.y_body_rot = angle(&mut script);
    let mut lines = Vec::new();
    for tick in 0..TICKS {
        mob.old = mob.position;
        let [x, y, z] = mob.position;
        match script.next_int_bounded(12) {
            0 => {
                let wanted = [
                    x + offset(&mut script, 16.0),
                    mob.eye_y() + offset(&mut script, 4.0),
                    z + offset(&mut script, 16.0),
                ];
                controls.look.set_look_at(&mob, wanted);
            }
            1 => {
                let wanted = [
                    x + offset(&mut script, 16.0),
                    mob.eye_y() + offset(&mut script, 4.0),
                    z + offset(&mut script, 16.0),
                ];
                let speed = script.next_float() * 30.0;
                let angle = script.next_float() * 90.0;
                controls.look.set_look_at_with(wanted, speed, angle);
            }
            2 | 3 => {
                let wanted_x = x + offset(&mut script, 10.0);
                let wanted_y = y + f64::from(script.next_int_bounded(3) - 1);
                let wanted_z = z + offset(&mut script, 10.0);
                let speed = 0.5 + script.next_double();
                controls
                    .movement
                    .set_wanted_position([wanted_x, wanted_y, wanted_z], speed);
            }
            4 => {
                let forwards = script.next_float() * 2.0 - 1.0;
                let right = script.next_float() * 2.0 - 1.0;
                controls.movement.strafe(forwards, right);
            }
            5 => mob.navigating = script.next_boolean(),
            6 => mob.ground = script.next_boolean(),
            7 => controls.movement.set_wanted_position([x, y, z], 1.0),
            8 => controls.look.set_look_at(&mob, [x, mob.eye_y(), z]),
            _ => {}
        }
        let navigating = mob.navigating;
        controls.tick(&mut mob, navigating);
        let [mut x, _, mut z] = mob.position;
        if script.next_int_bounded(3) != 0 {
            x += offset(&mut script, 0.4);
            z += offset(&mut script, 0.4);
        }
        let y = f64::from(script.next_int_bounded(5)) * 0.25;
        mob.position = [x, y, z];
        body.tick(&mut mob);
        lines.push(format!(
            "{seed} {tick} {} {} {} {} {} {} {} {}",
            bits(mob.y_rot),
            bits(mob.x_rot),
            bits(mob.y_head_rot),
            bits(mob.y_body_rot),
            bits(mob.speed),
            bits(mob.zza),
            bits(mob.xxa),
            mob.jumping
        ));
    }
    lines
}

#[test]
fn controls_match_vanilla() {
    let mut args = vec![TICKS.to_string()];
    args.extend(SEEDS.iter().map(i64::to_string));
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let vanilla = run_java(
        env!("CARGO_MANIFEST_DIR"),
        "tests/ControlParity.java",
        &args,
        &[],
    );
    let ours: Vec<String> = SEEDS.iter().flat_map(|&seed| ours(seed)).collect();
    compare_lines(&vanilla, &ours);
}
