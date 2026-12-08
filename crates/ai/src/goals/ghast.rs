use calcite_java::mth::{RAD_TO_DEG, atan2, floor};
use calcite_random::RandomSource;

use crate::brain::behaviors::within_home_point;
use crate::combat::CombatView;
use crate::controls::{Controlled, MoveStyle, Operation};
use crate::flags::{Flag, Flags};
use crate::rotation::view_vector;
use crate::selector::Goal;

const MAX_ATTEMPTS: i32 = 64;
const WANDER: f32 = 16.0;
const NEAR_SQR: f64 = 1.0;
const FAR_SQR: f64 = 3600.0;
const SIGHT_SQR: f64 = 4096.0;
const WARN_TIME: i32 = 10;
const SHOOT_TIME: i32 = 20;
const RELOAD_TIME: i32 = -40;
const WARN_EVENT: i32 = 1015;
const SHOOT_EVENT: i32 = 1016;
const MUZZLE: f64 = 4.0;
const LIFT: f64 = 0.5;
const MIN_FLOAT: i32 = 2;
const FLOAT_SPREAD: i32 = 5;
const FLIGHT_GAIN: f64 = 5.0;
const FLIGHT_DIVISOR: f64 = 3.0;
const NEAR: f64 = 1.0e-5_f32 as f64;
const DIRECTIONS: [[i32; 3]; 6] = [
    [0, -1, 0],
    [0, 1, 0],
    [0, 0, -1],
    [0, 0, 1],
    [-1, 0, 0],
    [1, 0, 0],
];

pub trait GhastView: CombatView {
    fn silent(&self) -> bool;

    fn set_charging(&mut self, charging: bool);

    fn level_event(&mut self, event: i32);

    fn shoot_large_fireball(&mut self, position: [f64; 3], direction: [f64; 3]);

    fn motion_blocking_height(&self, x: i32, z: i32) -> i32;

    fn min_y(&self) -> i32;

    fn clear_flight(&self, travel: [f64; 3], careful: bool) -> bool;

    fn air(&self, block: [i32; 3]) -> bool;

    fn stop_in_place(&mut self);
}

fn normalize([x, y, z]: [f64; 3]) -> [f64; 3] {
    let length = (x * x + y * y + z * z).sqrt();
    if length < NEAR {
        [0.0; 3]
    } else {
        [x / length, y / length, z / length]
    }
}

pub fn ghast_flight<C: GhastView>(mob: &mut C) {
    let MoveStyle::Ghast {
        float_duration,
        careful,
        stopped,
    } = mob.controls().movement.style
    else {
        return;
    };
    if mob.controls().held {
        return;
    }
    if stopped {
        mob.controls().movement.set_wait();
        mob.stop_in_place();
    }
    if mob.controls().movement.operation() != Operation::MoveTo {
        return;
    }
    let mut left = float_duration - 1;
    if float_duration <= 0 {
        left += mob.random().next_int_bounded(FLOAT_SPREAD) + MIN_FLOAT;
        let wanted = mob.controls().movement.wanted();
        let position = mob.body().position();
        let travel = [0, 1, 2].map(|axis| wanted[axis] - position[axis]);
        if mob.clear_flight(travel, careful) {
            let speed = mob.body().flying_speed() * FLIGHT_GAIN / FLIGHT_DIVISOR;
            let push = normalize(travel).map(|axis| axis * speed);
            mob.parts().0.push(push);
        } else {
            mob.controls().movement.set_wait();
        }
    }
    mob.controls().movement.style = MoveStyle::Ghast {
        float_duration: left,
        careful,
        stopped,
    };
}

fn wander(center: [f64; 3], random: &mut impl RandomSource) -> [f64; 3] {
    center.map(|axis| axis + f64::from((random.next_float() * 2.0 - 1.0) * WANDER))
}

fn good_target<C: GhastView>(mob: &C, target: [f64; 3], distance_to_blocks: i32) -> bool {
    if distance_to_blocks <= 0 {
        return true;
    }
    let block = target.map(floor);
    if !mob.air(block) {
        return false;
    }
    DIRECTIONS.iter().any(|step| {
        (1..distance_to_blocks)
            .any(|i| !mob.air([0, 1, 2].map(|axis| block[axis] + step[axis] * i)))
    })
}

fn fly_to_position<C: GhastView>(mob: &mut C, distance_to_blocks: i32) -> [f64; 3] {
    let center = mob.body().position();
    let mut result = None;
    for _ in 0..MAX_ATTEMPTS {
        let candidate = wander(center, mob.random());
        result = within_home_point(mob, candidate).then_some(candidate);
        if result.is_some_and(|candidate| good_target(mob, candidate, distance_to_blocks)) {
            return candidate;
        }
    }
    let [x, y, z] = match result {
        Some(result) => result,
        None => wander(center, mob.random()),
    };
    let height = mob.motion_blocking_height(floor(x), floor(z));
    if height < floor(y) && height > mob.min_y() {
        [x, center[1] - (center[1] - y).abs(), z]
    } else {
        [x, y, z]
    }
}

pub struct RandomFloatAroundGoal {
    distance_to_blocks: i32,
}

impl RandomFloatAroundGoal {
    pub fn new(distance_to_blocks: i32) -> RandomFloatAroundGoal {
        RandomFloatAroundGoal { distance_to_blocks }
    }
}

impl<C: GhastView> Goal<C> for RandomFloatAroundGoal {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Move])
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        let movement = &mob.controls().movement;
        let (has_wanted, wanted) = (movement.has_wanted(), movement.wanted());
        if !has_wanted {
            return true;
        }
        let position = mob.body().position();
        let distance: f64 = (0..3)
            .map(|axis| (wanted[axis] - position[axis]) * (wanted[axis] - position[axis]))
            .sum();
        !(NEAR_SQR..=FAR_SQR).contains(&distance)
    }

    fn can_continue_to_use(&mut self, _mob: &mut C) -> bool {
        false
    }

    fn start(&mut self, mob: &mut C) {
        let target = fly_to_position(mob, self.distance_to_blocks);
        mob.controls().movement.set_wanted_position(target, 1.0);
    }
}

fn yaw_towards(x: f64, z: f64) -> f32 {
    -(atan2(x, z) as f32) * RAD_TO_DEG
}

pub struct GhastLookGoal;

impl<C: GhastView> Goal<C> for GhastLookGoal {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Look])
    }

    fn can_use(&mut self, _mob: &mut C) -> bool {
        true
    }

    fn requires_update_every_tick(&self) -> bool {
        true
    }

    fn tick(&mut self, mob: &mut C) {
        let yaw = match mob.target().and_then(|id| mob.glimpse(id)) {
            None => {
                let [x, _, z] = mob.body().delta_movement();
                Some(yaw_towards(x, z))
            }
            Some(target) if mob.distance_to_sqr(target.position) < SIGHT_SQR => {
                let [x, _, z] = mob.body().position();
                Some(yaw_towards(target.position[0] - x, target.position[2] - z))
            }
            Some(_) => None,
        };
        if let Some(yaw) = yaw {
            let body = mob.parts().0;
            body.set_y_rot(yaw);
            body.set_y_body_rot(yaw);
        }
    }
}

#[derive(Default)]
pub struct GhastShootFireballGoal {
    charge_time: i32,
}

impl GhastShootFireballGoal {
    fn shoot<C: GhastView>(mob: &mut C, target: [f64; 3]) {
        let body = mob.body();
        let [vx, _, vz] = view_vector(body.x_rot(), body.y_head_rot());
        let [x, y, z] = body.position();
        let middle = y + f64::from(body.height()) * 0.5;
        let muzzle = [x + vx * MUZZLE, middle + LIFT, z + vz * MUZZLE];
        let direction = [
            target[0] - muzzle[0],
            target[1] - muzzle[1],
            target[2] - muzzle[2],
        ];
        if !mob.silent() {
            mob.level_event(SHOOT_EVENT);
        }
        mob.shoot_large_fireball(muzzle, normalize(direction));
    }
}

impl<C: GhastView> Goal<C> for GhastShootFireballGoal {
    fn flags(&self) -> Flags {
        Flags::of(&[])
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        mob.target().is_some()
    }

    fn start(&mut self, _mob: &mut C) {
        self.charge_time = 0;
    }

    fn stop(&mut self, mob: &mut C) {
        mob.set_charging(false);
    }

    fn requires_update_every_tick(&self) -> bool {
        true
    }

    fn tick(&mut self, mob: &mut C) {
        let Some(target) = mob.target().and_then(|id| mob.glimpse(id)) else {
            return;
        };
        if mob.distance_to_sqr(target.position) < SIGHT_SQR && mob.line_of_sight(&target) {
            self.charge_time += 1;
            if self.charge_time == WARN_TIME && !mob.silent() {
                mob.level_event(WARN_EVENT);
            }
            if self.charge_time == SHOOT_TIME {
                let [x, y, z] = target.position;
                Self::shoot(mob, [x, y + f64::from(target.size[1]) * 0.5, z]);
                self.charge_time = RELOAD_TIME;
            }
        } else if self.charge_time > 0 {
            self.charge_time -= 1;
        }
        mob.set_charging(self.charge_time > WARN_TIME);
    }
}
