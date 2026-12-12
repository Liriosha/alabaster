use super::movement::{MAX_TURN, MIN_SPEED_SQR, x_rot_towards, y_rot_towards};
use super::{Controlled, MoveControl, Operation};
use crate::rotation::rotlerp;

const NEAR: f64 = 1.0e-5f32 as f64;

impl MoveControl {
    pub(super) fn tick_flying(
        &mut self,
        mob: &mut (impl Controlled + ?Sized),
        max_turn: i32,
        hovers_in_place: bool,
    ) {
        if self.operation != Operation::MoveTo {
            if !hovers_in_place {
                mob.set_no_gravity(false);
            }
            mob.set_yya(0.0);
            mob.set_zza(0.0);
            return;
        }
        self.operation = Operation::Wait;
        mob.set_no_gravity(true);
        let [x, y, z] = mob.position();
        let (xd, yd, zd) = (self.wanted[0] - x, self.wanted[1] - y, self.wanted[2] - z);
        if xd * xd + yd * yd + zd * zd < MIN_SPEED_SQR {
            mob.set_yya(0.0);
            mob.set_zza(0.0);
            return;
        }
        mob.set_y_rot(rotlerp(mob.y_rot(), y_rot_towards(xd, zd), MAX_TURN));
        let attribute = if mob.on_ground() {
            mob.movement_speed()
        } else {
            mob.flying_speed()
        };
        let speed = (self.speed_modifier * attribute) as f32;
        mob.set_speed(speed);
        let sd = (xd * xd + zd * zd).sqrt();
        if yd.abs() > NEAR || sd.abs() > NEAR {
            mob.set_x_rot(rotlerp(mob.x_rot(), x_rot_towards(yd, sd), max_turn as f32));
            mob.set_yya(if yd > 0.0 { speed } else { -speed });
        }
    }
}
