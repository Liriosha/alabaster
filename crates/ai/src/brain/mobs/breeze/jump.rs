use crate::brain::behavior::{Conditions, Task};
use crate::brain::behaviors::{java_shuffle, jump_vector_for_angle};
use crate::brain::keys::{
    BREEZE_JUMP_COOLDOWN, BREEZE_JUMP_INHALING, BREEZE_JUMP_TARGET, BREEZE_LEAVING_WATER,
    BREEZE_SHOOT,
};
use crate::brain::kinds::MemoryKind;
use crate::brain::memory::MemoryStatus;
use crate::brain::vec::normalize;
use crate::combat::CombatView;
use crate::controls::Controlled;
use crate::mob::Fluid;

use super::{
    BreezeSound, BreezeView, INHALING, LONG_JUMPING, STANDING, attack_target, distance_sqr,
    has_line_of_sight, point_behind,
};

pub const LONG_JUMP_TIME_OUT: i32 = 200;
const REQUIRED_AIR_BLOCKS_ABOVE: i32 = 4;
const JUMP_COOLDOWN_TICKS: i64 = 10;
const JUMP_COOLDOWN_WHEN_HURT_TICKS: i64 = 2;
const INHALING_DURATION_TICKS: i64 = 10;
const SHOOT_AFTER_LANDING_TICKS: i64 = 100;
const MAX_JUMP_VELOCITY_MULTIPLIER: f32 = 0.058_333_334;
const TOO_CLOSE_DISTANCE: f32 = 4.0;
const SNAP_REACH: f64 = 10.0;
const ALLOWED_ANGLES: [i32; 5] = [40, 55, 60, 75, 80];
const ENTRY: [(MemoryKind, MemoryStatus); 7] = [
    (MemoryKind::AttackTarget, MemoryStatus::ValuePresent),
    (MemoryKind::BreezeJumpCooldown, MemoryStatus::ValueAbsent),
    (MemoryKind::BreezeJumpInhaling, MemoryStatus::Registered),
    (MemoryKind::BreezeJumpTarget, MemoryStatus::Registered),
    (MemoryKind::BreezeShoot, MemoryStatus::ValueAbsent),
    (MemoryKind::WalkTarget, MemoryStatus::ValueAbsent),
    (MemoryKind::BreezeLeavingWater, MemoryStatus::Registered),
];

fn center_of([x, y, z]: [i32; 3]) -> [f64; 3] {
    [f64::from(x) + 0.5, f64::from(y) + 0.5, f64::from(z) + 0.5]
}

fn bottom_center_of([x, y, z]: [i32; 3]) -> [f64; 3] {
    [f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5]
}

fn block_containing(point: [f64; 3]) -> [i32; 3] {
    point.map(|axis| axis.floor() as i32)
}

fn distance_to(a: [f64; 3], b: [f64; 3]) -> f32 {
    let [x, y, z] = [0, 1, 2].map(|axis| (a[axis] - b[axis]) as f32);
    (x * x + y * y + z * z).sqrt()
}

fn snap_to_surface<C: BreezeView>(mob: &C, [x, y, z]: [f64; 3]) -> Option<[i32; 3]> {
    let surface = mob
        .clip_colliders([x, y, z], [x, y - SNAP_REACH, z])
        .or_else(|| mob.clip_colliders([x, y, z], [x, y + SNAP_REACH, z]))?;
    let [bx, by, bz] = block_containing(surface);
    Some([bx, by + 1, bz])
}

fn can_jump_from_current_position<C: BreezeView>(mob: &C) -> bool {
    if mob.on_honey() {
        return false;
    }
    let [x, y, z] = mob.body().block_position();
    (1..=REQUIRED_AIR_BLOCKS_ABOVE).all(|above| mob.air_or_water([x, y + above, z]))
}

fn find_jump_target<C: BreezeView>(mob: &mut C, target: i32) -> Option<[i32; 3]> {
    let enemy = mob.living(target)?.glimpse.position;
    let own = mob.body().position();
    let range = CombatView::follow_range(mob);
    if distance_sqr(enemy, own) >= range * range {
        mob.memories_mut().erase(MemoryKind::AttackTarget);
        return None;
    }
    if distance_to(enemy, own) - TOO_CLOSE_DISTANCE <= 0.0 || !can_jump_from_current_position(mob) {
        return None;
    }
    let behind = point_behind(mob, target)?;
    let landing = snap_to_surface(mob, behind)?;
    let [x, y, z] = landing;
    if mob.dangerous([x, y - 1, z]) {
        return None;
    }
    let visible = has_line_of_sight(mob, center_of(landing))
        || has_line_of_sight(mob, center_of([x, y + REQUIRED_AIR_BLOCKS_ABOVE, z]));
    visible.then_some(landing)
}

pub fn can_run<C: BreezeView>(mob: &mut C) -> bool {
    if !mob.body().on_ground() && !mob.in_water() {
        return false;
    }
    if mob.fluid_height(Fluid::Floatable) > mob.fluid_jump_threshold() || mob.in_lava() {
        return false;
    }
    if mob.memories().has(MemoryKind::BreezeJumpTarget) {
        return true;
    }
    let Some(target) = attack_target(mob) else {
        return false;
    };
    let Some(landing) = find_jump_target(mob, target) else {
        return false;
    };
    mob.memories_mut().set(BREEZE_JUMP_TARGET, landing);
    true
}

fn optimal_jump_vector<C: BreezeView>(mob: &mut C, target: [f64; 3]) -> Option<[f64; 3]> {
    let mut angles = ALLOWED_ANGLES;
    java_shuffle(&mut angles, mob.random());
    let max_velocity = MAX_JUMP_VELOCITY_MULTIPLIER * CombatView::follow_range(mob) as f32;
    let vector = angles
        .into_iter()
        .find_map(|angle| jump_vector_for_angle(mob, target, max_velocity, angle, false))?;
    let boost = mob.jump_boost_power();
    if boost == 0.0 {
        return Some(vector);
    }
    let lift = normalize(vector)[1] * f64::from(boost);
    Some([vector[0], vector[1] + lift, vector[2]])
}

fn finished_inhaling<C: BreezeView>(mob: &C) -> bool {
    !mob.memories().has(MemoryKind::BreezeJumpInhaling) && mob.pose() == INHALING
}

fn finished_jumping<C: BreezeView>(mob: &C) -> bool {
    let landed_in_water = mob.in_water() && !mob.memories().has(MemoryKind::BreezeLeavingWater);
    mob.pose() == LONG_JUMPING && (mob.body().on_ground() || landed_in_water)
}

#[derive(Default)]
pub struct LongJump;

impl LongJump {
    fn jump<C: BreezeView>(&self, mob: &mut C, in_water: bool) {
        let target = mob.memories().get_copy(BREEZE_JUMP_TARGET);
        let Some(vector) =
            target.and_then(|target| optimal_jump_vector(mob, bottom_center_of(target)))
        else {
            mob.set_pose(STANDING);
            return;
        };
        if in_water {
            mob.memories_mut().set(BREEZE_LEAVING_WATER, ());
        }
        mob.play_breeze_sound(BreezeSound::Jump);
        mob.set_pose(LONG_JUMPING);
        let body_rot = mob.body().y_body_rot();
        mob.parts().0.set_y_rot(body_rot);
        mob.set_discard_friction(true);
        mob.set_delta_movement(vector);
    }

    fn land<C: BreezeView>(&self, mob: &mut C) {
        mob.play_breeze_sound(BreezeSound::Land);
        mob.set_pose(STANDING);
        mob.set_discard_friction(false);
        let cooldown = if mob.memories().has(MemoryKind::HurtBy) {
            JUMP_COOLDOWN_WHEN_HURT_TICKS
        } else {
            JUMP_COOLDOWN_TICKS
        };
        mob.memories_mut()
            .set_with_expiry(BREEZE_JUMP_COOLDOWN, (), cooldown);
        mob.memories_mut()
            .set_with_expiry(BREEZE_SHOOT, (), SHOOT_AFTER_LANDING_TICKS);
    }
}

impl<C: BreezeView> Task<C> for LongJump {
    fn entry_condition(&self) -> &Conditions {
        &ENTRY
    }

    fn check_extra_start_conditions(&mut self, mob: &mut C) -> bool {
        can_run(mob)
    }

    fn can_still_use(&mut self, mob: &mut C, _time: i64) -> bool {
        mob.pose() != STANDING && !mob.memories().has(MemoryKind::BreezeJumpCooldown)
    }

    fn start(&mut self, mob: &mut C, _time: i64) {
        if !mob.memories().has(MemoryKind::BreezeJumpInhaling) {
            mob.memories_mut()
                .set_with_expiry(BREEZE_JUMP_INHALING, (), INHALING_DURATION_TICKS);
        }
        mob.set_pose(INHALING);
        mob.play_breeze_sound(BreezeSound::Charge);
        if let Some(target) = mob.memories().get_copy(BREEZE_JUMP_TARGET) {
            mob.look_at(center_of(target));
        }
    }

    fn tick(&mut self, mob: &mut C, _time: i64) {
        let in_water = mob.in_water();
        if !in_water && mob.memories().has(MemoryKind::BreezeLeavingWater) {
            mob.memories_mut().erase(MemoryKind::BreezeLeavingWater);
        }
        if finished_inhaling(mob) {
            self.jump(mob, in_water);
        } else if finished_jumping(mob) {
            self.land(mob);
        }
    }

    fn stop(&mut self, mob: &mut C, _time: i64) {
        if matches!(mob.pose(), LONG_JUMPING | INHALING) {
            mob.set_pose(STANDING);
        }
        mob.memories_mut().erase(MemoryKind::BreezeJumpTarget);
        mob.memories_mut().erase(MemoryKind::BreezeJumpInhaling);
        mob.memories_mut().erase(MemoryKind::BreezeLeavingWater);
    }
}
