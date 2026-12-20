use super::movement::{MAX_TURN, y_rot_towards};
use super::{Controlled, MoveControl, Operation};
use crate::rotation::rotlerp;

const NEAR: f64 = 1.0e-5f32 as f64;
const BUOYANCY: [f64; 3] = [0.0, 0.005, 0.0];
const HOME_RANGE: f64 = 16.0;
const AWAY_SLOWDOWN: f32 = 2.0;
const AWAY_MIN_SPEED: f32 = 0.08;
const BABY_SLOWDOWN: f32 = 3.0;
const BABY_MIN_SPEED: f32 = 0.06;
const LAND_SLOWDOWN: f32 = 2.0;
const LAND_MIN_SPEED: f32 = 0.06;
const ACCELERATION: f32 = 0.125;
const CLIMB: f64 = 0.1;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TurtleSteering {
    pub home: [i32; 3],
    pub baby: bool,
}

fn near_home(home: [i32; 3], position: [f64; 3]) -> bool {
    let distance: f64 = (0..3)
        .map(|axis| f64::from(home[axis]) + 0.5 - position[axis])
        .map(|delta| delta * delta)
        .sum();
    distance < HOME_RANGE * HOME_RANGE
}

fn slow_to(mob: &mut (impl Controlled + ?Sized), slowdown: f32, min: f32) {
    mob.set_speed((mob.speed() / slowdown).max(min));
}

fn update_speed(mob: &mut (impl Controlled + ?Sized), steering: &TurtleSteering) {
    if mob.in_water() {
        mob.push(BUOYANCY);
        if !near_home(steering.home, mob.position()) {
            slow_to(mob, AWAY_SLOWDOWN, AWAY_MIN_SPEED);
        }
        if steering.baby {
            slow_to(mob, BABY_SLOWDOWN, BABY_MIN_SPEED);
        }
    } else if mob.on_ground() {
        slow_to(mob, LAND_SLOWDOWN, LAND_MIN_SPEED);
    }
}

impl MoveControl {
    pub(super) fn tick_turtle(
        &mut self,
        mob: &mut (impl Controlled + ?Sized),
        steering: &TurtleSteering,
        navigating: bool,
    ) {
        update_speed(mob, steering);
        if self.operation != Operation::MoveTo || !navigating {
            mob.set_speed(0.0);
            return;
        }
        let [x, y, z] = mob.position();
        let (xd, yd, zd) = (self.wanted[0] - x, self.wanted[1] - y, self.wanted[2] - z);
        let dd = (xd * xd + yd * yd + zd * zd).sqrt();
        if dd < NEAR {
            mob.set_speed(0.0);
            return;
        }
        mob.set_y_rot(rotlerp(mob.y_rot(), y_rot_towards(xd, zd), MAX_TURN));
        mob.set_y_body_rot(mob.y_rot());
        let target_speed = (self.speed_modifier * mob.movement_speed()) as f32;
        let current = mob.speed();
        mob.set_speed(current + ACCELERATION * (target_speed - current));
        mob.push([0.0, f64::from(mob.speed()) * (yd / dd) * CLIMB, 0.0]);
    }
}
