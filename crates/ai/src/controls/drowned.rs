use super::movement::{MAX_TURN, y_rot_towards};
use super::{Controlled, JumpControl, MoveControl, Operation};
use crate::rotation::rotlerp;

const LIFT: [f64; 3] = [0.0, 0.002, 0.0];
const SINK: [f64; 3] = [0.0, -0.008, 0.0];
const ACCELERATION: f32 = 0.125;
const HORIZONTAL_PUSH: f64 = 0.005;
const VERTICAL_PUSH: f64 = 0.1;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DrownedSteering {
    pub swimming: bool,
    pub rising: bool,
}

impl MoveControl {
    pub(super) fn tick_drowned(
        &mut self,
        mob: &mut (impl Controlled + ?Sized),
        jump: &mut JumpControl,
        steering: DrownedSteering,
        navigating: bool,
    ) {
        if !steering.swimming {
            if !mob.on_ground() {
                mob.push(SINK);
            }
            self.tick_walking(mob, jump);
            return;
        }
        if steering.rising {
            mob.push(LIFT);
        }
        if self.operation != Operation::MoveTo || !navigating {
            mob.set_speed(0.0);
            return;
        }
        let [x, y, z] = mob.position();
        let (xd, yd, zd) = (self.wanted[0] - x, self.wanted[1] - y, self.wanted[2] - z);
        let dd = (xd * xd + yd * yd + zd * zd).sqrt();
        let yd = yd / dd;
        mob.set_y_rot(rotlerp(mob.y_rot(), y_rot_towards(xd, zd), MAX_TURN));
        mob.set_y_body_rot(mob.y_rot());
        let target_speed = (self.speed_modifier * mob.movement_speed()) as f32;
        let current = mob.speed();
        let speed = current + ACCELERATION * (target_speed - current);
        mob.set_speed(speed);
        let speed = f64::from(speed);
        mob.push([
            speed * xd * HORIZONTAL_PUSH,
            speed * yd * VERTICAL_PUSH,
            speed * zd * HORIZONTAL_PUSH,
        ]);
    }
}
