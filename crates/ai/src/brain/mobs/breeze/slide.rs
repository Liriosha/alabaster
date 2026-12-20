use calcite_random::RandomSource;

use crate::brain::behavior::{Conditions, Task};
use crate::brain::behaviors::MoveToTargetSink;
use crate::brain::keys::{BREEZE_SHOOT, WALK_TARGET};
use crate::brain::kinds::MemoryKind;
use crate::brain::memory::{MemoryStatus, PositionTracker, WalkTarget};
use crate::brain::vec::{add, length, normalize, scale, subtract};
use crate::controls::Controlled;
use crate::goals::pos_away;

use super::{
    BreezeSound, BreezeView, SLIDE_SPEED, SLIDING, STANDING, attack_target, distance_sqr,
    has_line_of_sight, point_behind,
};

const SHOOT_AFTER_SLIDE_TICKS: i64 = 60;
const INNER_CIRCLE_RADIUS: f64 = 4.0;
const INNER_CIRCLE_HEIGHT: f64 = 10.0;
const AWAY_DISTANCE: i32 = 5;
const MIDDLE_CIRCLE: (f64, f64) = (8.0, 4.0);
const SLIDE_CLOSE_ENOUGH: i32 = 1;
const ENTRY: [(MemoryKind, MemoryStatus); 4] = [
    (MemoryKind::AttackTarget, MemoryStatus::ValuePresent),
    (MemoryKind::WalkTarget, MemoryStatus::ValueAbsent),
    (MemoryKind::BreezeJumpCooldown, MemoryStatus::ValueAbsent),
    (MemoryKind::BreezeShoot, MemoryStatus::ValueAbsent),
];

#[derive(Default)]
pub struct SlideToTargetSink {
    sink: MoveToTargetSink,
}

impl<C: BreezeView> Task<C> for SlideToTargetSink {
    fn entry_condition(&self) -> &Conditions {
        Task::<C>::entry_condition(&self.sink)
    }

    fn check_extra_start_conditions(&mut self, mob: &mut C) -> bool {
        self.sink.check_extra_start_conditions(mob)
    }

    fn can_still_use(&mut self, mob: &mut C, time: i64) -> bool {
        self.sink.can_still_use(mob, time)
    }

    fn start(&mut self, mob: &mut C, time: i64) {
        self.sink.start(mob, time);
        mob.play_breeze_sound(BreezeSound::Slide);
        mob.set_pose(SLIDING);
    }

    fn tick(&mut self, mob: &mut C, time: i64) {
        self.sink.tick(mob, time);
    }

    fn stop(&mut self, mob: &mut C, time: i64) {
        self.sink.stop(mob, time);
        mob.set_pose(STANDING);
        if mob.memories().has(MemoryKind::AttackTarget) {
            mob.memories_mut()
                .set_with_expiry(BREEZE_SHOOT, (), SHOOT_AFTER_SLIDE_TICKS);
        }
    }
}

fn within_inner_circle<C: BreezeView>(mob: &C, target: [f64; 3]) -> bool {
    let [x, y, z] = mob
        .body()
        .block_position()
        .map(|axis| f64::from(axis) + 0.5);
    let (dx, dy, dz) = (x - target[0], y - target[1], z - target[2]);
    dx * dx + dz * dz < INNER_CIRCLE_RADIUS * INNER_CIRCLE_RADIUS && dy.abs() < INNER_CIRCLE_HEIGHT
}

fn point_in_middle_circle<C: BreezeView>(mob: &mut C, enemy: [f64; 3]) -> [f64; 3] {
    let own = mob.body().position();
    let direction = subtract(enemy, own);
    let (start, end) = MIDDLE_CIRCLE;
    let delta = mob.random().next_double();
    let distance = length(direction) - (start + delta * (end - start));
    add(own, scale(normalize(direction), distance))
}

fn point_away<C: BreezeView>(mob: &mut C, enemy: [f64; 3]) -> Option<[f64; 3]> {
    let away = pos_away(mob, AWAY_DISTANCE, AWAY_DISTANCE, enemy)?;
    let farther = distance_sqr(enemy, away) > distance_sqr(enemy, mob.body().position());
    (has_line_of_sight(mob, away) && farther).then_some(away)
}

#[derive(Default)]
pub struct Slide;

impl<C: BreezeView> Task<C> for Slide {
    fn entry_condition(&self) -> &Conditions {
        &ENTRY
    }

    fn check_extra_start_conditions(&mut self, mob: &mut C) -> bool {
        mob.body().on_ground() && !mob.in_water() && mob.pose() == STANDING
    }

    fn start(&mut self, mob: &mut C, _time: i64) {
        let Some(target) = attack_target(mob) else {
            return;
        };
        let Some(enemy) = mob.living(target).map(|living| living.glimpse.position) else {
            return;
        };
        let away = if within_inner_circle(mob, enemy) {
            point_away(mob, enemy)
        } else {
            None
        };
        let position = match away {
            Some(away) => Some(away),
            None if mob.random().next_boolean() => point_behind(mob, target),
            None => Some(point_in_middle_circle(mob, enemy)),
        };
        let Some(position) = position else {
            return;
        };
        let block = position.map(|axis| axis.floor() as i32);
        let walk = WalkTarget {
            target: PositionTracker::Block(block),
            speed: SLIDE_SPEED,
            close_enough: SLIDE_CLOSE_ENOUGH,
        };
        mob.memories_mut().set(WALK_TARGET, walk);
    }
}
