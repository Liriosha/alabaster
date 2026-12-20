use crate::brain::behavior::{Conditions, Task};
use crate::brain::keys::{
    BREEZE_SHOOT, BREEZE_SHOOT_CHARGING, BREEZE_SHOOT_COOLDOWN, BREEZE_SHOOT_RECOVERING,
};
use crate::brain::kinds::MemoryKind;
use crate::brain::memory::MemoryStatus;
use crate::controls::Controlled;

use super::{BreezeSound, BreezeView, SHOOTING, STANDING, attack_target, distance_sqr};

const ATTACK_RANGE_SQR: f64 = 256.0;
const SHOOT_INITIAL_DELAY_TICKS: i32 = 15;
const SHOOT_RECOVER_DELAY_TICKS: i32 = 4;
const SHOOT_COOLDOWN_TICKS: i64 = 10;
const STUCK_SHOOT_TICKS: i64 = 60;
pub const SHOOT_TIME_OUT: i32 = SHOOT_INITIAL_DELAY_TICKS + 1 + SHOOT_RECOVER_DELAY_TICKS;
const SHOOT_ENTRY: [(MemoryKind, MemoryStatus); 7] = [
    (MemoryKind::AttackTarget, MemoryStatus::ValuePresent),
    (MemoryKind::BreezeShootCooldown, MemoryStatus::ValueAbsent),
    (MemoryKind::BreezeShootCharging, MemoryStatus::ValueAbsent),
    (MemoryKind::BreezeShootRecover, MemoryStatus::ValueAbsent),
    (MemoryKind::BreezeShoot, MemoryStatus::ValuePresent),
    (MemoryKind::WalkTarget, MemoryStatus::ValueAbsent),
    (MemoryKind::BreezeJumpTarget, MemoryStatus::ValueAbsent),
];
const STUCK_ENTRY: [(MemoryKind, MemoryStatus); 5] = [
    (MemoryKind::AttackTarget, MemoryStatus::ValuePresent),
    (MemoryKind::BreezeJumpInhaling, MemoryStatus::ValueAbsent),
    (MemoryKind::BreezeJumpTarget, MemoryStatus::ValueAbsent),
    (MemoryKind::WalkTarget, MemoryStatus::ValueAbsent),
    (MemoryKind::BreezeShoot, MemoryStatus::ValueAbsent),
];

#[derive(Default)]
pub struct Shoot;

impl<C: BreezeView> Task<C> for Shoot {
    fn entry_condition(&self) -> &Conditions {
        &SHOOT_ENTRY
    }

    fn check_extra_start_conditions(&mut self, mob: &mut C) -> bool {
        if mob.pose() != STANDING {
            return false;
        }
        let Some(target) = attack_target(mob).and_then(|target| mob.living(target)) else {
            return false;
        };
        let within =
            distance_sqr(mob.body().position(), target.glimpse.position) < ATTACK_RANGE_SQR;
        if !within {
            mob.memories_mut().erase(MemoryKind::BreezeShoot);
        }
        within
    }

    fn can_still_use(&mut self, mob: &mut C, _time: i64) -> bool {
        mob.memories().has(MemoryKind::AttackTarget) && mob.memories().has(MemoryKind::BreezeShoot)
    }

    fn start(&mut self, mob: &mut C, _time: i64) {
        if mob.memories().has(MemoryKind::AttackTarget) {
            mob.set_pose(SHOOTING);
        }
        mob.memories_mut().set_with_expiry(
            BREEZE_SHOOT_CHARGING,
            (),
            i64::from(SHOOT_INITIAL_DELAY_TICKS),
        );
        mob.play_breeze_sound(BreezeSound::Inhale);
    }

    fn tick(&mut self, mob: &mut C, _time: i64) {
        let Some(target) = attack_target(mob) else {
            return;
        };
        let Some(living) = mob.living(target) else {
            return;
        };
        mob.look_at(living.glimpse.position);
        if mob.memories().has(MemoryKind::BreezeShootCharging)
            || mob.memories().has(MemoryKind::BreezeShootRecover)
        {
            return;
        }
        mob.memories_mut().set_with_expiry(
            BREEZE_SHOOT_RECOVERING,
            (),
            i64::from(SHOOT_RECOVER_DELAY_TICKS),
        );
        mob.shoot_wind_charge(target);
        mob.play_breeze_sound(BreezeSound::Shoot);
    }

    fn stop(&mut self, mob: &mut C, _time: i64) {
        if mob.pose() == SHOOTING {
            mob.set_pose(STANDING);
        }
        mob.memories_mut()
            .set_with_expiry(BREEZE_SHOOT_COOLDOWN, (), SHOOT_COOLDOWN_TICKS);
        mob.memories_mut().erase(MemoryKind::BreezeShoot);
    }
}

#[derive(Default)]
pub struct ShootWhenStuck;

impl<C: BreezeView> Task<C> for ShootWhenStuck {
    fn entry_condition(&self) -> &Conditions {
        &STUCK_ENTRY
    }

    fn check_extra_start_conditions(&mut self, mob: &mut C) -> bool {
        mob.passenger() || mob.in_water() || mob.levitating()
    }

    fn start(&mut self, mob: &mut C, _time: i64) {
        mob.memories_mut()
            .set_with_expiry(BREEZE_SHOOT, (), STUCK_SHOOT_TICKS);
    }
}
