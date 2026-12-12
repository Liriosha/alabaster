use calcite_random::RandomSource;

use crate::brain::behavior::{Conditions, Trigger};
use crate::brain::by_mob::ByTarget;
use crate::brain::keys::{ATTACK_TARGET, LOOK_TARGET, WALK_TARGET};
use crate::brain::kinds::MemoryKind;
use crate::brain::memory::{EntityRef, Memory, MemoryStatus, PositionTracker, WalkTarget};
use crate::brain::view::BrainMob;

const NEARBY_OFFSET: i32 = 3;

pub struct StartCelebratingIfTargetDead<D> {
    duration: i64,
    dances: D,
    location: Memory<[i32; 3]>,
    dancing: Memory<bool>,
    entry: [(MemoryKind, MemoryStatus); 4],
}

impl<D> StartCelebratingIfTargetDead<D> {
    pub fn new(
        duration: i32,
        dances: D,
        location: Memory<[i32; 3]>,
        dancing: Memory<bool>,
    ) -> StartCelebratingIfTargetDead<D> {
        let entry = [
            (MemoryKind::AttackTarget, MemoryStatus::ValuePresent),
            (MemoryKind::AngryAt, MemoryStatus::Registered),
            (location.kind, MemoryStatus::ValueAbsent),
            (dancing.kind, MemoryStatus::Registered),
        ];
        StartCelebratingIfTargetDead {
            duration: i64::from(duration),
            dances,
            location,
            dancing,
            entry,
        }
    }
}

impl<C: BrainMob, D: ByTarget<C, bool>> Trigger<C> for StartCelebratingIfTargetDead<D> {
    fn conditions(&self) -> &Conditions {
        &self.entry
    }

    fn run(&mut self, mob: &mut C, _time: i64) -> bool {
        let EntityRef(target) = mob
            .memories()
            .get_copy(ATTACK_TARGET)
            .expect("the attack target is present");
        let Some(living) = mob.living(target).filter(|living| !living.glimpse.alive) else {
            return false;
        };
        if self.dances.of(mob, target) {
            mob.memories_mut()
                .set_with_expiry(self.dancing, true, self.duration);
        }
        let block = living.glimpse.position.map(|axis| axis.floor() as i32);
        mob.memories_mut()
            .set_with_expiry(self.location, block, self.duration);
        let player = mob
            .combatant(target)
            .is_some_and(|combatant| combatant.player);
        if !player || mob.forgive_dead_players() {
            mob.memories_mut().erase(MemoryKind::AttackTarget);
            mob.memories_mut().erase(MemoryKind::AngryAt);
        }
        true
    }
}

pub struct GoToTargetLocation {
    location: Memory<[i32; 3]>,
    close_enough: i32,
    speed: f32,
    entry: [(MemoryKind, MemoryStatus); 4],
}

impl GoToTargetLocation {
    pub fn new(location: Memory<[i32; 3]>, close_enough: i32, speed: f32) -> GoToTargetLocation {
        let entry = [
            (location.kind, MemoryStatus::ValuePresent),
            (MemoryKind::AttackTarget, MemoryStatus::ValueAbsent),
            (MemoryKind::WalkTarget, MemoryStatus::ValueAbsent),
            (MemoryKind::LookTarget, MemoryStatus::Registered),
        ];
        GoToTargetLocation {
            location,
            close_enough,
            speed,
            entry,
        }
    }
}

impl<C: BrainMob> Trigger<C> for GoToTargetLocation {
    fn conditions(&self) -> &Conditions {
        &self.entry
    }

    fn run(&mut self, mob: &mut C, _time: i64) -> bool {
        let location = mob
            .memories()
            .get_copy(self.location)
            .expect("the location is present");
        let here = mob.block_position();
        let squared: f64 = (0..3)
            .map(|axis| f64::from(location[axis] - here[axis]).powi(2))
            .sum();
        let close = f64::from(self.close_enough);
        if squared >= close * close {
            let x = mob.level_random().next_int_bounded(NEARBY_OFFSET) - 1;
            let z = mob.level_random().next_int_bounded(NEARBY_OFFSET) - 1;
            let target = PositionTracker::Block([location[0] + x, location[1], location[2] + z]);
            mob.memories_mut().set(LOOK_TARGET, target);
            mob.memories_mut().set(
                WALK_TARGET,
                WalkTarget {
                    target,
                    speed: self.speed,
                    close_enough: self.close_enough,
                },
            );
        }
        true
    }
}
