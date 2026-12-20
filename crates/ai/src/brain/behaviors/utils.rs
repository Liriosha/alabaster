use crate::brain::keys::{LOOK_TARGET, WALK_TARGET};
use crate::brain::kinds::MemoryKind;
use crate::brain::memory::{MemoryType, PositionTracker, WalkTarget};
use crate::brain::vec::{normalize, scale, subtract};
use crate::brain::view::Seer;

pub const THROW_VELOCITY: f64 = 0.3_f32 as f64;

pub fn throw_delta(from: [f64; 3], target: [f64; 3]) -> [f64; 3] {
    scale(normalize(subtract(target, from)), THROW_VELOCITY)
}

pub fn entity_tracker(id: i32, track_eye_height: bool) -> PositionTracker {
    PositionTracker::Entity {
        id,
        track_eye_height,
        target_eye_height: false,
    }
}

pub fn look_at_entity<C: Seer>(mob: &mut C, looker: i32, target: i32) {
    let tracker = entity_tracker(target, true);
    if looker == mob.me() {
        mob.memories_mut().set(LOOK_TARGET, tracker);
    } else {
        mob.remember_for(looker, MemoryKind::LookTarget, Some(tracker.wrap()));
    }
}

pub fn set_walk_and_look_target_memories<C: Seer>(
    mob: &mut C,
    walker: i32,
    target: PositionTracker,
    speed: f32,
    close_enough: i32,
) {
    let walk = WalkTarget {
        target,
        speed,
        close_enough,
    };
    if walker == mob.me() {
        mob.memories_mut().set(LOOK_TARGET, target);
        mob.memories_mut().set(WALK_TARGET, walk);
    } else {
        mob.remember_for(walker, MemoryKind::LookTarget, Some(target.wrap()));
        mob.remember_for(walker, MemoryKind::WalkTarget, Some(walk.wrap()));
    }
}

pub fn lock_gaze_and_walk_to_each_other<C: Seer>(
    mob: &mut C,
    other: i32,
    speed: f32,
    close_enough: i32,
) {
    let me = mob.me();
    look_at_entity(mob, me, other);
    look_at_entity(mob, other, me);
    set_walk_and_look_target_memories(mob, me, entity_tracker(other, true), speed, close_enough);
    set_walk_and_look_target_memories(mob, other, entity_tracker(me, true), speed, close_enough);
}

pub fn closer_than(a: [f64; 3], b: [f64; 3], distance: f64) -> bool {
    let (xd, yd, zd) = (a[0] - b[0], a[1] - b[1], a[2] - b[2]);
    xd * xd + yd * yd + zd * zd < distance * distance
}
