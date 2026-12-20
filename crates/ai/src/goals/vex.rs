use calcite_java::mth::{RAD_TO_DEG, atan2};
use calcite_random::RandomSource;

use crate::combat::CombatView;
use crate::controls::{Controlled, MoveStyle};
use crate::flags::{Flag, Flags};
use crate::goals::random_pos::within_home;
use crate::goals::target::Tracking;
use crate::selector::{Goal, reduced_tick_delay};

const MOVE_CHANCE: i32 = 7;
const CHARGE_MIN_SQR: f64 = 4.0;
const CHARGE_REAIM_SQR: f64 = 9.0;
const CHARGE_SPEED: f64 = 1.0;
const WANDER_SPEED: f64 = 0.25;
const WANDER_ATTEMPTS: usize = 3;
const WANDER_HORIZONTAL: i32 = 15;
const WANDER_VERTICAL: i32 = 11;
const WANDER_LOOK_Y: f32 = 180.0;
const WANDER_LOOK_X: f32 = 20.0;
const PUSH_SCALE: f64 = 0.05;
const ARRIVAL_DRAG: f64 = 0.5;

pub trait VexView: CombatView {
    fn charging(&self) -> bool;

    fn set_charging(&mut self, charging: bool);

    fn play_charge_sound(&mut self);

    fn bound_origin(&self) -> Option<[i32; 3]>;

    fn empty_block(&self, block: [i32; 3]) -> bool;

    fn touches(&self, target: i32) -> bool;

    fn owner_target(&self) -> Option<i32>;

    fn bounding_size(&self) -> f64;

    fn set_delta_movement(&mut self, delta: [f64; 3]);
}

fn yaw_towards(x: f64, z: f64) -> f32 {
    -(atan2(x, z) as f32) * RAD_TO_DEG
}

pub fn vex_flight<C: VexView>(mob: &mut C) {
    if !matches!(mob.controls().movement.style, MoveStyle::Vex)
        || !mob.controls().movement.has_wanted()
    {
        return;
    }
    let wanted = mob.controls().movement.wanted();
    let speed = mob.controls().movement.speed_modifier();
    let position = mob.body().position();
    let delta = [0, 1, 2].map(|axis| wanted[axis] - position[axis]);
    let length = (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt();
    if length < mob.bounding_size() {
        mob.controls().movement.set_wait();
        let slowed = mob.body().delta_movement().map(|axis| axis * ARRIVAL_DRAG);
        mob.set_delta_movement(slowed);
        return;
    }
    let scale = speed * PUSH_SCALE / length;
    mob.parts().0.push(delta.map(|axis| axis * scale));
    let yaw = match mob.target().and_then(|id| mob.glimpse(id)) {
        None => {
            let [x, _, z] = mob.body().delta_movement();
            yaw_towards(x, z)
        }
        Some(target) => yaw_towards(
            target.position[0] - position[0],
            target.position[2] - position[2],
        ),
    };
    let body = mob.parts().0;
    body.set_y_rot(yaw);
    let turned = body.y_rot();
    body.set_y_body_rot(turned);
}

fn eye_position<C: VexView>(mob: &C, target: i32) -> Option<[f64; 3]> {
    mob.glimpse(target)
        .map(|glimpse| [glimpse.position[0], glimpse.eye_y, glimpse.position[2]])
}

pub struct VexChargeAttackGoal;

impl<C: VexView> Goal<C> for VexChargeAttackGoal {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Move])
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        let Some(target) = mob
            .target()
            .and_then(|id| mob.glimpse(id))
            .filter(|target| target.alive)
        else {
            return false;
        };
        if mob.controls().movement.has_wanted()
            || mob
                .random()
                .next_int_bounded(reduced_tick_delay(MOVE_CHANCE))
                != 0
        {
            return false;
        }
        mob.distance_to_sqr(target.position) > CHARGE_MIN_SQR
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        mob.controls().movement.has_wanted()
            && mob.charging()
            && mob
                .target()
                .and_then(|id| mob.glimpse(id))
                .is_some_and(|target| target.alive)
    }

    fn start(&mut self, mob: &mut C) {
        if let Some(eyes) = mob.target().and_then(|id| eye_position(mob, id)) {
            mob.controls()
                .movement
                .set_wanted_position(eyes, CHARGE_SPEED);
        }
        mob.set_charging(true);
        mob.play_charge_sound();
    }

    fn stop(&mut self, mob: &mut C) {
        mob.set_charging(false);
    }

    fn requires_update_every_tick(&self) -> bool {
        true
    }

    fn tick(&mut self, mob: &mut C) {
        let Some(target) = mob.target() else {
            return;
        };
        if mob.touches(target) {
            mob.hurt_target(target);
            mob.set_charging(false);
            return;
        }
        let Some(glimpse) = mob.glimpse(target) else {
            return;
        };
        if mob.distance_to_sqr(glimpse.position) < CHARGE_REAIM_SQR {
            mob.controls().movement.set_wanted_position(
                [glimpse.position[0], glimpse.eye_y, glimpse.position[2]],
                CHARGE_SPEED,
            );
        }
    }
}

pub struct VexRandomMoveGoal;

impl<C: VexView> Goal<C> for VexRandomMoveGoal {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Move])
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        !mob.controls().movement.has_wanted()
            && mob
                .random()
                .next_int_bounded(reduced_tick_delay(MOVE_CHANCE))
                == 0
    }

    fn can_continue_to_use(&mut self, _mob: &mut C) -> bool {
        false
    }

    fn tick(&mut self, mob: &mut C) {
        let origin = mob
            .bound_origin()
            .unwrap_or_else(|| mob.body().block_position());
        for _ in 0..WANDER_ATTEMPTS {
            let random = mob.random();
            let dx = random.next_int_bounded(WANDER_HORIZONTAL) - WANDER_HORIZONTAL / 2;
            let dy = random.next_int_bounded(WANDER_VERTICAL) - WANDER_VERTICAL / 2;
            let dz = random.next_int_bounded(WANDER_HORIZONTAL) - WANDER_HORIZONTAL / 2;
            let block = [origin[0] + dx, origin[1] + dy, origin[2] + dz];
            if !mob.empty_block(block) {
                continue;
            }
            let center = block.map(|axis| f64::from(axis) + 0.5);
            mob.controls()
                .movement
                .set_wanted_position(center, WANDER_SPEED);
            if mob.target().is_none() {
                mob.controls()
                    .look
                    .set_look_at_with(center, WANDER_LOOK_Y, WANDER_LOOK_X);
            }
            break;
        }
    }
}

pub struct VexCopyOwnerTargetGoal {
    tracking: Tracking,
}

impl Default for VexCopyOwnerTargetGoal {
    fn default() -> VexCopyOwnerTargetGoal {
        VexCopyOwnerTargetGoal {
            tracking: Tracking::new(false),
        }
    }
}

impl<C: VexView> Goal<C> for VexCopyOwnerTargetGoal {
    fn flags(&self) -> Flags {
        Flags::NONE
    }

    fn can_use(&mut self, mob: &mut C) -> bool {
        let Some(target) = mob.owner_target().and_then(|id| mob.combatant(id)) else {
            return false;
        };
        target.glimpse.id != mob.id() && target.seen_by_anyone && within_home(mob, target.block())
    }

    fn can_continue_to_use(&mut self, mob: &mut C) -> bool {
        self.tracking.can_continue_to_use(mob)
    }

    fn start(&mut self, mob: &mut C) {
        let target = mob.owner_target();
        mob.set_target(target);
        self.tracking.start();
    }

    fn stop(&mut self, mob: &mut C) {
        self.tracking.stop(mob);
    }
}
