use crate::support;

use calcite_ai::{BodyRotationControl, Controlled, Controls, LookStyle, MoveStyle, SmoothSwimming};
use calcite_parity::{compare_lines, run_java};
use calcite_random::{LegacyRandom, RandomSource};
use support::{TestMob, angle, bits, offset};

const SEEDS: [i64; 4] = [8, 91, 4040, -7];
const TICKS: i32 = 2000;
const STYLES: i32 = 4;
const FLYING_SPEED: f64 = 0.4;

fn double_bits(value: f64) -> String {
    (value.to_bits() as i64).to_string()
}

fn steer(controls: &mut Controls, style: i32) {
    let swimming = |in_water_speed_modifier, apply_gravity| {
        MoveStyle::SmoothSwimming(SmoothSwimming {
            max_turn_x: 85,
            max_turn_y: 10,
            in_water_speed_modifier,
            outside_water_speed_modifier: 0.1,
            apply_gravity,
        })
    };
    let (movement, look) = match style {
        0 => (
            MoveStyle::Flying {
                max_turn: 10,
                hovers_in_place: false,
            },
            LookStyle::Default,
        ),
        1 => (
            MoveStyle::Flying {
                max_turn: 20,
                hovers_in_place: true,
            },
            LookStyle::Default,
        ),
        2 => (
            swimming(0.02, true),
            LookStyle::SmoothSwimming {
                max_y_rot_from_center: 10,
            },
        ),
        _ => (
            swimming(0.5, false),
            LookStyle::SmoothSwimming {
                max_y_rot_from_center: 20,
            },
        ),
    };
    controls.movement.style = movement;
    controls.look.style = look;
}

fn ours(seed: i64, style: i32) -> Vec<String> {
    let mut script = LegacyRandom::new(seed);
    let mut mob = TestMob::new();
    mob.flying_speed = FLYING_SPEED;
    let mut controls = Controls::default();
    steer(&mut controls, style);
    let mut body = BodyRotationControl::default();
    mob.set_y_rot(angle(&mut script));
    mob.y_head_rot = angle(&mut script);
    mob.y_body_rot = angle(&mut script);
    let mut lines = Vec::new();
    for tick in 0..TICKS {
        mob.old = mob.position;
        let [x, y, z] = mob.position;
        match script.next_int_bounded(14) {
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
                let wanted = [
                    x + offset(&mut script, 10.0),
                    y + offset(&mut script, 6.0),
                    z + offset(&mut script, 10.0),
                ];
                let speed = 0.5 + script.next_double();
                controls.movement.set_wanted_position(wanted, speed);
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
            9 => mob.water = script.next_int_bounded(3) != 0,
            10 => controls.movement.set_wait(),
            11 => mob.delta = [0.0; 3],
            _ => {}
        }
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
            "{seed} {style} {tick} {} {} {} {} {} {} {} {} {} {} {} {} {}",
            bits(mob.y_rot),
            bits(mob.x_rot),
            bits(mob.y_head_rot),
            bits(mob.y_body_rot),
            bits(mob.speed),
            bits(mob.zza),
            bits(mob.xxa),
            bits(mob.yya),
            mob.jumping,
            mob.no_gravity,
            double_bits(dx),
            double_bits(dy),
            double_bits(dz),
        ));
    }
    lines
}

#[test]
fn flying_and_swimming_controls_match_vanilla() {
    let mut args = vec![TICKS.to_string()];
    args.extend(SEEDS.iter().map(i64::to_string));
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let vanilla = run_java(
        env!("CARGO_MANIFEST_DIR"),
        "tests/SteeringParity.java",
        &args,
        &[],
    );
    let ours: Vec<String> = SEEDS
        .iter()
        .flat_map(|&seed| (0..STYLES).flat_map(move |style| ours(seed, style)))
        .collect();
    compare_lines(&vanilla, &ours);
}
