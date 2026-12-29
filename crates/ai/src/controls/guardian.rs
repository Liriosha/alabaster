use calcite_java::mth::{DEG_TO_RAD, atan2, rad_to_deg};

use super::{Controlled, LookControl, MoveControl, Operation, RIGHT_ANGLE};
use crate::rotation::rotlerp;

const MAX_TURN: f32 = 90.0;
const ACCELERATION: f32 = 0.125;
const SWAY: f64 = 0.05;
const SWAY_RATE: f64 = 0.5;
const BOB_RATE: f64 = 0.75;
const BOB_SHARE: f64 = 0.25;
const CLIMB: f64 = 0.1;
const LOOK_AHEAD: f64 = 2.0;
const LOOK_EASE: f64 = 0.125;
const LOOK_TURN: f32 = 10.0;
const LOOK_TILT: f32 = 40.0;

fn lerp(alpha: f64, from: f64, to: f64) -> f64 {
    from + alpha * (to - from)
}

impl MoveControl {
    pub(super) fn tick_guardian(
        &mut self,
        mob: &mut (impl Controlled + ?Sized),
        look: &mut LookControl,
        (phase, navigating): (i32, bool),
    ) -> bool {
        if self.operation != Operation::MoveTo || !navigating {
            mob.set_speed(0.0);
            return false;
        }
        let [x, y, z] = mob.position();
        let delta = [self.wanted[0] - x, self.wanted[1] - y, self.wanted[2] - z];
        let length = (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt();
        let [xd, yd, zd] = delta.map(|axis| axis / length);
        let y_rot_d = rad_to_deg(atan2(delta[2], delta[0])) as f32 - RIGHT_ANGLE;
        mob.set_y_rot(rotlerp(mob.y_rot(), y_rot_d, MAX_TURN));
        mob.set_y_body_rot(mob.y_rot());
        let target_speed = (self.speed_modifier * mob.movement_speed()) as f32;
        let speed = mob.speed() + ACCELERATION * (target_speed - mob.speed());
        mob.set_speed(speed);
        let push = calcite_math::sin(f64::from(phase) * SWAY_RATE) * SWAY;
        let yaw = f64::from(mob.y_rot() * DEG_TO_RAD);
        let (cos, sin) = (calcite_math::cos(yaw), calcite_math::sin(yaw));
        let y_push = calcite_math::sin(f64::from(phase) * BOB_RATE) * SWAY;
        mob.push([
            push * cos,
            y_push * (sin + cos) * BOB_SHARE + f64::from(speed) * yd * CLIMB,
            push * sin,
        ]);
        let fresh = [
            x + xd * LOOK_AHEAD,
            mob.eye_y() + yd / length,
            z + zd * LOOK_AHEAD,
        ];
        let old = if look.is_looking_at_target() {
            look.wanted()
        } else {
            fresh
        };
        let eased = [0, 1, 2].map(|axis| lerp(LOOK_EASE, old[axis], fresh[axis]));
        look.set_look_at_with(eased, LOOK_TURN, LOOK_TILT);
        true
    }
}
