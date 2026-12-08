use super::Controlled;
use crate::rotation::rotate_if_necessary;

const HEAD_STABLE_ANGLE: f32 = 15.0;
const DELAY_UNTIL_FACING_FORWARD: i32 = 10;
const TICKS_TO_FACE_FORWARD: f32 = 10.0;
const MOVING_SQR: f64 = 2.500_000_3e-7_f32 as f64;

#[derive(Clone, Copy, Debug, Default)]
pub struct BodyRotationControl {
    head_stable_time: i32,
    last_stable_y_head_rot: f32,
    pub rigid: bool,
}

impl BodyRotationControl {
    pub fn tick(&mut self, mob: &mut (impl Controlled + ?Sized)) {
        if self.rigid {
            mob.set_y_head_rot(mob.y_body_rot());
            mob.set_y_body_rot(mob.y_rot());
        } else if is_moving(mob) {
            mob.set_y_body_rot(mob.y_rot());
            let limit = mob.max_head_y_rot() as f32;
            mob.set_y_head_rot(rotate_if_necessary(
                mob.y_head_rot(),
                mob.y_body_rot(),
                limit,
            ));
            self.last_stable_y_head_rot = mob.y_head_rot();
            self.head_stable_time = 0;
        } else if !mob.carries_mob_passenger() {
            if (mob.y_head_rot() - self.last_stable_y_head_rot).abs() > HEAD_STABLE_ANGLE {
                self.head_stable_time = 0;
                self.last_stable_y_head_rot = mob.y_head_rot();
                let limit = mob.max_head_y_rot() as f32;
                mob.set_y_body_rot(rotate_if_necessary(
                    mob.y_body_rot(),
                    mob.y_head_rot(),
                    limit,
                ));
            } else {
                self.head_stable_time += 1;
                if self.head_stable_time > DELAY_UNTIL_FACING_FORWARD {
                    self.rotate_head_towards_front(mob);
                }
            }
        }
    }

    fn rotate_head_towards_front(&self, mob: &mut (impl Controlled + ?Sized)) {
        let since = self.head_stable_time - DELAY_UNTIL_FACING_FORWARD;
        let fraction = clamp_unit(since as f32 / TICKS_TO_FACE_FORWARD);
        let remaining = mob.max_head_y_rot() as f32 * (1.0 - fraction);
        mob.set_y_body_rot(rotate_if_necessary(
            mob.y_body_rot(),
            mob.y_head_rot(),
            remaining,
        ));
    }
}

fn is_moving(mob: &(impl Controlled + ?Sized)) -> bool {
    let [x, _, z] = mob.position();
    let [old_x, _, old_z] = mob.old_position();
    let (xd, zd) = (x - old_x, z - old_z);
    xd * xd + zd * zd > MOVING_SQR
}

fn clamp_unit(value: f32) -> f32 {
    if value < 0.0 { 0.0 } else { value.min(1.0) }
}
