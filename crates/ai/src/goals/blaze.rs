use calcite_random::RandomSource;

use crate::combat::{CombatView, can_attack};
use crate::controls::Controlled;
use crate::flags::{Flag, Flags};
use crate::selector::Goal;

const MELEE_RANGE_SQR: f64 = 4.0;
const MELEE_INTERVAL: i32 = 20;
const CHARGE_TIME: i32 = 60;
const VOLLEY_INTERVAL: i32 = 6;
const LAST_VOLLEY_STEP: i32 = 4;
const REST_TIME: i32 = 100;
const SPREAD: f64 = 2.297;
const LOOK_SPEED: f32 = 10.0;
const CHASE_UNSEEN_TICKS: i32 = 5;
const NEAR: f64 = 1.0e-5f32 as f64;

pub trait BlazeView: CombatView {
    fn silent(&self) -> bool;

    fn set_charged(&mut self, charged: bool);

    fn shoot_sound(&mut self);

    fn shoot_small_fireball(&mut self, direction: [f64; 3]);
}

#[derive(Default)]
pub struct BlazeAttackGoal {
    attack_step: i32,
    attack_time: i32,
    last_seen: i32,
}

fn normalize([x, y, z]: [f64; 3]) -> [f64; 3] {
    let length = (x * x + y * y + z * z).sqrt();
    if length < NEAR {
        [0.0; 3]
    } else {
        [x / length, y / length, z / length]
    }
}

impl BlazeAttackGoal {
    fn volley<C: BlazeView>(&mut self, mob: &mut C, distance: f64, [xd, yd, zd]: [f64; 3]) {
        self.attack_step += 1;
        if self.attack_step == 1 {
            self.attack_time = CHARGE_TIME;
            mob.set_charged(true);
        } else if self.attack_step <= LAST_VOLLEY_STEP {
            self.attack_time = VOLLEY_INTERVAL;
        } else {
            self.attack_time = REST_TIME;
            self.attack_step = 0;
            mob.set_charged(false);
        }
        if self.attack_step <= 1 {
            return;
        }
        let sqd = distance.sqrt().sqrt() * 0.5;
        if !mob.silent() {
            mob.shoot_sound();
        }
        let random = mob.random();
        let x = random.triangle(xd, SPREAD * sqd);
        let z = random.triangle(zd, SPREAD * sqd);
        mob.shoot_small_fireball(normalize([x, yd, z]));
    }
}

impl<C: BlazeView> Goal<C> for BlazeAttackGoal {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Move, Flag::Look])
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        let Some(target) = mob.target().and_then(|id| mob.combatant(id)) else {
            return false;
        };
        target.glimpse.alive && can_attack(mob, &target)
    }

    fn start(&mut self, _mob: &mut C) {
        self.attack_step = 0;
    }

    fn stop(&mut self, mob: &mut C) {
        mob.set_charged(false);
        self.last_seen = 0;
    }

    fn requires_update_every_tick(&self) -> bool {
        true
    }

    fn tick(&mut self, mob: &mut C) {
        self.attack_time -= 1;
        let Some(target) = mob.target().and_then(|id| mob.glimpse(id)) else {
            return;
        };
        let seen = mob.has_line_of_sight(&target);
        if seen {
            self.last_seen = 0;
        } else {
            self.last_seen += 1;
        }
        let distance = mob.distance_to_sqr(target.position);
        let follow = mob.follow_range();
        let [x, y, z] = target.position;
        if distance < MELEE_RANGE_SQR {
            if !seen {
                return;
            }
            if self.attack_time <= 0 {
                self.attack_time = MELEE_INTERVAL;
                mob.hurt_target(target.id);
            }
            mob.controls()
                .movement
                .set_wanted_position(target.position, 1.0);
        } else if distance < follow * follow && seen {
            let body = mob.body();
            let [bx, by, bz] = body.position();
            let middle = y + f64::from(target.size[1]) * 0.5;
            let own_middle = by + f64::from(body.height()) * 0.5;
            let offsets = [x - bx, middle - own_middle, z - bz];
            if self.attack_time <= 0 {
                self.volley(mob, distance, offsets);
            }
            mob.controls()
                .look
                .set_look_at_with([x, target.eye_y, z], LOOK_SPEED, LOOK_SPEED);
        } else if self.last_seen < CHASE_UNSEEN_TICKS {
            mob.controls().movement.set_wanted_position([x, y, z], 1.0);
        }
    }
}
