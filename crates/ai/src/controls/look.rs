use calcite_java::mth::{RAD_TO_DEG, atan2, rad_to_deg, wrap_degrees, wrap_degrees_90};

use super::{Controlled, RIGHT_ANGLE};
use crate::rotation::{rotate_if_necessary, rotate_towards};

const LOOK_TICKS: i32 = 2;
const RETURN_TURN: f32 = 10.0;
const NEAR: f64 = 1.0e-5f32 as f64;
const HEAD_TILT_X: f32 = 10.0;
const HEAD_TILT_Y: f32 = 20.0;
const LEVEL_TURN: f32 = 5.0;
const BODY_CATCH_UP: f32 = 4.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LookStyle {
    #[default]
    Default,
    SmoothSwimming {
        max_y_rot_from_center: i32,
    },
    Bee {
        angry: bool,
        pollinating: bool,
    },
    Shulker {
        up: u8,
    },
    Still,
    Squared,
    HappyGhast {
        still: bool,
    },
}

#[derive(Clone, Copy, Debug, Default)]
pub struct LookControl {
    y_max_rot_speed: f32,
    x_max_rot_angle: f32,
    look_at_cooldown: i32,
    wanted: [f64; 3],
    pub style: LookStyle,
}

impl LookControl {
    pub fn traced(&self) -> (i32, [f64; 3]) {
        (self.look_at_cooldown, self.wanted)
    }

    pub fn set_look_at(&mut self, mob: &(impl Controlled + ?Sized), wanted: [f64; 3]) {
        let (speed, angle) = (mob.head_rot_speed() as f32, mob.max_head_x_rot() as f32);
        self.set_look_at_with(wanted, speed, angle);
    }

    pub fn set_look_at_with(
        &mut self,
        wanted: [f64; 3],
        y_max_rot_speed: f32,
        x_max_rot_angle: f32,
    ) {
        self.wanted = wanted;
        self.y_max_rot_speed = y_max_rot_speed;
        self.x_max_rot_angle = x_max_rot_angle;
        self.look_at_cooldown = LOOK_TICKS;
    }

    pub fn is_looking_at_target(&self) -> bool {
        self.look_at_cooldown > 0
    }

    pub fn wanted(&self) -> [f64; 3] {
        self.wanted
    }

    pub fn tick(&mut self, mob: &mut (impl Controlled + ?Sized), navigating: bool) {
        match self.style {
            LookStyle::Default => {
                let reset_x_rot = mob.resets_x_rot_on_tick();
                self.tick_default(mob, navigating, reset_x_rot)
            }
            LookStyle::Bee { angry: true, .. } | LookStyle::Still => {}
            LookStyle::Bee { pollinating, .. } => self.tick_default(mob, navigating, !pollinating),
            LookStyle::SmoothSwimming {
                max_y_rot_from_center,
            } => self.tick_smooth_swimming(mob, navigating, max_y_rot_from_center as f32),
            LookStyle::Shulker { up } => self.tick_shulker(mob, up),
            LookStyle::Squared => {
                let y_rot = mob.y_rot();
                mob.set_y_rot(y_rot - wrap_degrees_90(y_rot));
                let y_rot = mob.y_rot();
                mob.set_y_head_rot(y_rot);
            }
            LookStyle::HappyGhast { still } => self.tick_happy_ghast(mob, still),
        }
    }

    fn tick_happy_ghast(&mut self, mob: &mut (impl Controlled + ?Sized), still: bool) {
        if still {
            let close_angle = wrap_degrees_90(mob.y_rot());
            mob.set_y_rot(mob.y_rot() - close_angle);
            mob.set_y_head_rot(mob.y_rot());
        } else if self.look_at_cooldown > 0 {
            self.look_at_cooldown -= 1;
            let [x, _, z] = mob.position();
            mob.set_y_rot(facing_yaw(self.wanted[0] - x, self.wanted[2] - z));
            mob.set_y_body_rot(mob.y_rot());
            mob.set_y_head_rot(mob.y_body_rot());
        } else {
            let [x, _, z] = mob.delta_movement();
            mob.set_y_rot(facing_yaw(x, z));
            mob.set_y_body_rot(mob.y_rot());
        }
    }

    fn tick_shulker(&mut self, mob: &mut (impl Controlled + ?Sized), up: u8) {
        if mob.resets_x_rot_on_tick() {
            mob.set_x_rot(0.0);
        }
        if self.look_at_cooldown > 0 {
            self.look_at_cooldown -= 1;
            let [x, _, z] = mob.position();
            let out = [
                self.wanted[0] - x,
                self.wanted[1] - mob.eye_y(),
                self.wanted[2] - z,
            ];
            if let Some(y_rot) = super::shulker_look::y_rot_d(up, out) {
                mob.set_y_head_rot(rotate_towards(
                    mob.y_head_rot(),
                    y_rot,
                    self.y_max_rot_speed,
                ));
            }
            mob.set_x_rot(rotate_towards(mob.x_rot(), 0.0, self.x_max_rot_angle));
        } else {
            mob.set_y_head_rot(rotate_towards(
                mob.y_head_rot(),
                mob.y_body_rot(),
                RETURN_TURN,
            ));
        }
    }

    fn tick_smooth_swimming(
        &mut self,
        mob: &mut (impl Controlled + ?Sized),
        navigating: bool,
        max_y_rot_from_center: f32,
    ) {
        if self.look_at_cooldown > 0 {
            self.look_at_cooldown -= 1;
            if let Some(y_rot) = self.y_rot_d(mob) {
                mob.set_y_head_rot(rotate_towards(
                    mob.y_head_rot(),
                    y_rot + HEAD_TILT_Y,
                    self.y_max_rot_speed,
                ));
            }
            if let Some(x_rot) = self.x_rot_d(mob) {
                mob.set_x_rot(rotate_towards(
                    mob.x_rot(),
                    x_rot + HEAD_TILT_X,
                    self.x_max_rot_angle,
                ));
            }
        } else {
            if !navigating {
                mob.set_x_rot(rotate_towards(mob.x_rot(), 0.0, LEVEL_TURN));
            }
            mob.set_y_head_rot(rotate_towards(
                mob.y_head_rot(),
                mob.y_body_rot(),
                self.y_max_rot_speed,
            ));
        }
        let head_diff_body = wrap_degrees(mob.y_head_rot() - mob.y_body_rot());
        if head_diff_body < -max_y_rot_from_center {
            mob.set_y_body_rot(mob.y_body_rot() - BODY_CATCH_UP);
        } else if head_diff_body > max_y_rot_from_center {
            mob.set_y_body_rot(mob.y_body_rot() + BODY_CATCH_UP);
        }
    }

    fn tick_default(
        &mut self,
        mob: &mut (impl Controlled + ?Sized),
        navigating: bool,
        reset_x_rot: bool,
    ) {
        if reset_x_rot {
            mob.set_x_rot(0.0);
        }
        if self.look_at_cooldown > 0 {
            self.look_at_cooldown -= 1;
            if let Some(y_rot) = self.y_rot_d(mob) {
                mob.set_y_head_rot(rotate_towards(
                    mob.y_head_rot(),
                    y_rot,
                    self.y_max_rot_speed,
                ));
            }
            if let Some(x_rot) = self.x_rot_d(mob) {
                mob.set_x_rot(rotate_towards(mob.x_rot(), x_rot, self.x_max_rot_angle));
            }
        } else {
            mob.set_y_head_rot(rotate_towards(
                mob.y_head_rot(),
                mob.y_body_rot(),
                RETURN_TURN,
            ));
        }
        if navigating {
            let limit = mob.max_head_y_rot() as f32;
            mob.set_y_head_rot(rotate_if_necessary(
                mob.y_head_rot(),
                mob.y_body_rot(),
                limit,
            ));
        }
    }

    fn x_rot_d(&self, mob: &(impl Controlled + ?Sized)) -> Option<f32> {
        let [x, _, z] = mob.position();
        let xd = self.wanted[0] - x;
        let yd = self.wanted[1] - mob.eye_y();
        let zd = self.wanted[2] - z;
        let sd = (xd * xd + zd * zd).sqrt();
        (yd.abs() > NEAR || sd.abs() > NEAR).then(|| (-rad_to_deg(atan2(yd, sd))) as f32)
    }

    fn y_rot_d(&self, mob: &(impl Controlled + ?Sized)) -> Option<f32> {
        let [x, _, z] = mob.position();
        let xd = self.wanted[0] - x;
        let zd = self.wanted[2] - z;
        (zd.abs() > NEAR || xd.abs() > NEAR).then(|| rad_to_deg(atan2(zd, xd)) as f32 - RIGHT_ANGLE)
    }
}

fn facing_yaw(x: f64, z: f64) -> f32 {
    -(atan2(x, z) as f32) * RAD_TO_DEG
}
