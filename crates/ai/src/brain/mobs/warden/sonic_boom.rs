use crate::brain::behavior::{Conditions, Task};
use crate::brain::keys::{
    ATTACK_COOLING_DOWN, SONIC_BOOM_COOLDOWN, SONIC_BOOM_SOUND_COOLDOWN, SONIC_BOOM_SOUND_DELAY,
};
use crate::brain::kinds::MemoryKind;
use crate::brain::memory::{Memories, MemoryStatus};
use crate::brain::vec::{add, length, normalize, subtract};
use crate::brain::view::BrainBody;

use super::{WardenSound, WardenView, attack_target};

const DISTANCE_XZ: f64 = 15.0;
const DISTANCE_Y: f64 = 20.0;
const CHEST_HEIGHT: f64 = 1.6_f32 as f64;
const EXTRA_STEPS: i32 = 7;
const SONIC_BOOM_EVENT: u8 = 62;
pub const SONIC_BOOM_COOLDOWN_TICKS: i32 = 40;
pub const DURATION: i32 = 60;
const TICKS_BEFORE_PLAYING_SOUND: i64 = 34;
const ENTRY: [(MemoryKind, MemoryStatus); 4] = [
    (MemoryKind::AttackTarget, MemoryStatus::ValuePresent),
    (MemoryKind::SonicBoomCooldown, MemoryStatus::ValueAbsent),
    (MemoryKind::SonicBoomSoundCooldown, MemoryStatus::Registered),
    (MemoryKind::SonicBoomSoundDelay, MemoryStatus::Registered),
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SonicBoomShot {
    pub target: i32,
    pub source: [f64; 3],
    pub normal: [f64; 3],
    pub steps: i32,
}

pub fn set_sonic_boom_cooldown(memories: &mut Memories, cooldown: i32) {
    memories.set_with_expiry(SONIC_BOOM_COOLDOWN, (), i64::from(cooldown));
}

fn aim<C: WardenView>(mob: &C, target: i32) -> Option<SonicBoomShot> {
    let living = mob.living(target)?;
    let source = add(
        BrainBody::position(mob),
        [0.0, CHEST_HEIGHT * f64::from(mob.dimension_scale()), 0.0],
    );
    let delta = subtract(living.eye_position(), source);
    let steps = length(delta).floor() as i32 + EXTRA_STEPS;
    Some(SonicBoomShot {
        target,
        source,
        normal: normalize(delta),
        steps,
    })
}

#[derive(Default)]
pub struct SonicBoom;

impl<C: WardenView> Task<C> for SonicBoom {
    fn entry_condition(&self) -> &Conditions {
        &ENTRY
    }

    fn check_extra_start_conditions(&mut self, mob: &mut C) -> bool {
        attack_target(mob)
            .is_some_and(|target| mob.closer_than_split(target, DISTANCE_XZ, DISTANCE_Y))
    }

    fn can_still_use(&mut self, _mob: &mut C, _time: i64) -> bool {
        true
    }

    fn start(&mut self, mob: &mut C, _time: i64) {
        mob.memories_mut()
            .set_with_expiry(ATTACK_COOLING_DOWN, true, i64::from(DURATION));
        mob.memories_mut()
            .set_with_expiry(SONIC_BOOM_SOUND_DELAY, (), TICKS_BEFORE_PLAYING_SOUND);
        mob.broadcast_event(SONIC_BOOM_EVENT);
        mob.play_warden_sound(WardenSound::SonicCharge);
    }

    fn tick(&mut self, mob: &mut C, _time: i64) {
        if let Some(position) = attack_target(mob)
            .and_then(|target| mob.glimpse(target))
            .map(|glimpse| glimpse.position)
        {
            let (body, controls) = mob.parts();
            controls.look.set_look_at(body, position);
        }
        if mob.memories().has(MemoryKind::SonicBoomSoundDelay)
            || mob.memories().has(MemoryKind::SonicBoomSoundCooldown)
        {
            return;
        }
        mob.memories_mut().set_with_expiry(
            SONIC_BOOM_SOUND_COOLDOWN,
            (),
            i64::from(DURATION) - TICKS_BEFORE_PLAYING_SOUND,
        );
        let Some(target) = attack_target(mob).filter(|&target| {
            mob.can_target(target) && mob.closer_than_split(target, DISTANCE_XZ, DISTANCE_Y)
        }) else {
            return;
        };
        if let Some(shot) = aim(mob, target) {
            mob.fire_sonic_boom(shot);
        }
    }

    fn stop(&mut self, mob: &mut C, _time: i64) {
        set_sonic_boom_cooldown(mob.memories_mut(), SONIC_BOOM_COOLDOWN_TICKS);
    }
}
