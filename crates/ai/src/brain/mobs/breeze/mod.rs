mod jump;
mod shoot;
mod slide;

use std::cell::Cell;

use calcite_random::RandomSource;

use crate::brain::Activity;
use crate::brain::behavior::BrainView;
use crate::brain::behaviors::{JumperView, direction_from_rotation};
use crate::brain::by_mob::ByTargetMut;
use crate::brain::keys::{ATTACK_TARGET, NEAREST_ATTACKABLE, NEAREST_LIVING_ENTITIES};
use crate::brain::kinds::MemoryKind;
use crate::brain::memory::{EntityRef, MemoryStatus};
use crate::brain::sensor::Sensor;
use crate::brain::sensors::{NearestLivingEntitySensor, attackable};
use crate::brain::vec::add;
use crate::brain::view::BrainMob;
use crate::combat::CombatView;
use crate::controls::Controlled;

pub use jump::{LONG_JUMP_TIME_OUT, LongJump};
pub use shoot::{SHOOT_TIME_OUT, Shoot, ShootWhenStuck};
pub use slide::{Slide, SlideToTargetSink};

pub const STANDING: i32 = 0;
pub const LONG_JUMPING: i32 = 6;
pub const SLIDING: i32 = 15;
pub const SHOOTING: i32 = 16;
pub const INHALING: i32 = 17;
pub const SLIDE_SPEED: f32 = 0.6;
pub const SLIDE_SINK_DURATION: (i32, i32) = (20, 40);
pub const IDLE_DURATION: (i32, i32) = (20, 100);
pub const SWIM_CHANCE: f32 = 0.8;
pub const LOOK_DURATION: (i32, i32) = (45, 90);
pub const TICKS_TO_REMEMBER_SEEN_TARGET: i32 = 100;
pub const FIGHT_REQUIREMENTS: [(MemoryKind, MemoryStatus); 2] = [
    (MemoryKind::AttackTarget, MemoryStatus::ValuePresent),
    (MemoryKind::WalkTarget, MemoryStatus::ValueAbsent),
];
const BEHIND_SPREAD: f32 = 90.0;
const HALF_TURN: f32 = 180.0;
const BEHIND_DISTANCE: (f32, f32) = (4.0, 8.0);
const MAX_LINE_OF_SIGHT_TEST_RANGE: f64 = 50.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BreezeSound {
    Slide,
    Charge,
    Jump,
    Land,
    Inhale,
    Shoot,
}

pub trait BreezeView: JumperView {
    fn pose(&self) -> i32;

    fn set_pose(&mut self, pose: i32);

    fn play_breeze_sound(&mut self, sound: BreezeSound);

    fn look_at(&mut self, target: [f64; 3]);

    fn shoot_wind_charge(&mut self, target: i32);

    fn head_rotation_of(&self, id: i32) -> Option<f32>;

    fn clip_colliders(&self, from: [f64; 3], to: [f64; 3]) -> Option<[f64; 3]>;

    fn air_or_water(&self, block: [i32; 3]) -> bool;

    fn dangerous(&self, block: [i32; 3]) -> bool;

    fn passenger(&self) -> bool;

    fn levitating(&self) -> bool;
}

pub fn update_activity<C: BrainView>(mob: &mut C) {
    mob.mind_mut()
        .set_active_activity_to_first_valid(&[Activity::Fight, Activity::Idle]);
}

pub fn attack_target<C: BrainView>(mob: &C) -> Option<i32> {
    mob.memories()
        .get_copy(ATTACK_TARGET)
        .map(|EntityRef(id)| id)
}

pub fn hurt_by_living<C: BrainMob>(mob: &mut C) -> Option<i32> {
    let attacker = mob
        .memories()
        .get_copy(crate::brain::keys::HURT_BY)?
        .attacker?;
    mob.living(attacker).map(|living| living.id())
}

pub fn nearest_attackable<C: BrainView>(mob: &mut C) -> Option<i32> {
    mob.memories()
        .get_copy(NEAREST_ATTACKABLE)
        .map(|EntityRef(id)| id)
}

fn distance_sqr(a: [f64; 3], b: [f64; 3]) -> f64 {
    let [x, y, z] = [0, 1, 2].map(|axis| a[axis] - b[axis]);
    x * x + y * y + z * z
}

fn lerp(delta: f32, (start, end): (f32, f32)) -> f32 {
    start + delta * (end - start)
}

fn point_behind<C: BreezeView>(mob: &mut C, target: i32) -> Option<[f64; 3]> {
    let position = mob.living(target)?.glimpse.position;
    let head = mob.head_rotation_of(target)?;
    let random = mob.random();
    let view_angle = head + HALF_TURN + random.next_gaussian() as f32 * BEHIND_SPREAD / 2.0;
    let distance = lerp(random.next_float(), BEHIND_DISTANCE);
    let direction = direction_from_rotation(0.0, view_angle).map(|axis| axis * f64::from(distance));
    Some(add(position, direction))
}

fn has_line_of_sight<C: BreezeView>(mob: &C, target: [f64; 3]) -> bool {
    let from = mob.body().position();
    let range = MAX_LINE_OF_SIGHT_TEST_RANGE.max(CombatView::follow_range(mob));
    if distance_sqr(target, from).sqrt() > range {
        return false;
    }
    mob.clip_colliders(from, target).is_none()
}

pub struct BreezeAttackEntitySensor;

impl<C: BrainMob> Sensor<C> for BreezeAttackEntitySensor {
    fn requires(&self) -> Vec<MemoryKind> {
        let mut kinds = Sensor::<C>::requires(&NearestLivingEntitySensor);
        kinds.push(MemoryKind::NearestAttackable);
        kinds
    }

    fn sense(&mut self, mob: &mut C) {
        Sensor::<C>::sense(&mut NearestLivingEntitySensor, mob);
        let nearby = mob
            .memories()
            .get(NEAREST_LIVING_ENTITIES)
            .map(|living| living.0.clone())
            .unwrap_or_default();
        let found = nearby.into_iter().find(|&id| {
            mob.combatant(id)
                .is_some_and(|target| !target.creative_or_spectator && attackable(mob, &target))
        });
        mob.memories_mut()
            .set_or_erase(NEAREST_ATTACKABLE, found.map(EntityRef));
    }
}

pub struct UnattackableForTicks {
    ticks: i32,
    positives_left: Cell<i32>,
}

impl UnattackableForTicks {
    pub fn new(ticks: i32) -> UnattackableForTicks {
        UnattackableForTicks {
            ticks,
            positives_left: Cell::new(0),
        }
    }
}

impl<C: BrainMob> ByTargetMut<C, bool> for UnattackableForTicks {
    fn of_mut(&self, mob: &mut C, target: i32) -> bool {
        if mob
            .combatant(target)
            .is_some_and(|combatant| attackable(mob, &combatant))
        {
            self.positives_left.set(self.ticks);
            return false;
        }
        let left = self.positives_left.get().wrapping_sub(1);
        self.positives_left.set(left);
        left < 0
    }
}
