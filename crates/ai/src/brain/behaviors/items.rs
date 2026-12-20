use crate::brain::behavior::{Conditions, Task, Trigger};
use crate::brain::by_mob::{ByMob, ByMobMut};
use crate::brain::keys::{
    ITEM_PICKUP_COOLDOWN_TICKS, LOOK_TARGET, NEAREST_VISIBLE_WANTED_ITEM, WALK_TARGET,
};
use crate::brain::kinds::MemoryKind;
use crate::brain::memory::{EntityRef, MemoryStatus, PositionTracker, WalkTarget};
use crate::brain::sensors::ItemSeer;
use crate::brain::view::{BrainMob, tracker_position};
use crate::controls::Controlled;

use super::utils::{closer_than, entity_tracker, set_walk_and_look_target_memories};

pub const GIVE_CLOSE_ENOUGH: i32 = 3;
const THROW_REACH: f64 = 3.0;
const WALK_REGISTERED: [(MemoryKind, MemoryStatus); 4] = [
    (MemoryKind::LookTarget, MemoryStatus::Registered),
    (MemoryKind::WalkTarget, MemoryStatus::Registered),
    (
        MemoryKind::NearestVisibleWantedItem,
        MemoryStatus::ValuePresent,
    ),
    (
        MemoryKind::ItemPickupCooldownTicks,
        MemoryStatus::Registered,
    ),
];
const WALK_ABSENT: [(MemoryKind, MemoryStatus); 4] = [
    (MemoryKind::LookTarget, MemoryStatus::Registered),
    (MemoryKind::WalkTarget, MemoryStatus::ValueAbsent),
    (
        MemoryKind::NearestVisibleWantedItem,
        MemoryStatus::ValuePresent,
    ),
    (
        MemoryKind::ItemPickupCooldownTicks,
        MemoryStatus::Registered,
    ),
];
const LOOK_AND_WALK: [(MemoryKind, MemoryStatus); 2] = [
    (MemoryKind::LookTarget, MemoryStatus::Registered),
    (MemoryKind::WalkTarget, MemoryStatus::Registered),
];
const GIVE: [(MemoryKind, MemoryStatus); 3] = [
    (MemoryKind::LookTarget, MemoryStatus::Registered),
    (MemoryKind::WalkTarget, MemoryStatus::Registered),
    (
        MemoryKind::ItemPickupCooldownTicks,
        MemoryStatus::Registered,
    ),
];

pub trait ItemThrower<C: ?Sized> {
    fn throw_item(&self, mob: &mut C, target: [f64; 3]);
}

impl<C: ?Sized, F: Fn(&mut C, [f64; 3])> ItemThrower<C> for F {
    fn throw_item(&self, mob: &mut C, target: [f64; 3]) {
        self(mob, target)
    }
}

pub struct GoToWantedItem<P> {
    predicate: P,
    speed: f32,
    interrupt_ongoing_walk: bool,
    max_distance: i32,
}

impl<P> GoToWantedItem<P> {
    pub fn new(
        predicate: P,
        speed: f32,
        interrupt_ongoing_walk: bool,
        max_distance: i32,
    ) -> GoToWantedItem<P> {
        GoToWantedItem {
            predicate,
            speed,
            interrupt_ongoing_walk,
            max_distance,
        }
    }
}

impl<C: ItemSeer, P: ByMob<C, bool>> Trigger<C> for GoToWantedItem<P> {
    fn conditions(&self) -> &Conditions {
        if self.interrupt_ongoing_walk {
            &WALK_REGISTERED
        } else {
            &WALK_ABSENT
        }
    }

    fn run(&mut self, mob: &mut C, _time: i64) -> bool {
        let EntityRef(item) = mob
            .memories()
            .get_copy(NEAREST_VISIBLE_WANTED_ITEM)
            .expect("the wanted item is present");
        let Some(glimpse) = mob.glimpse(item) else {
            return false;
        };
        let block = glimpse.position.map(|axis| axis.floor() as i32);
        let wanted = !mob.memories().has(MemoryKind::ItemPickupCooldownTicks)
            && self.predicate.of(mob)
            && closer_than(
                glimpse.position,
                mob.body().position(),
                f64::from(self.max_distance),
            )
            && mob.within_border(block)
            && mob.can_pick_up_loot();
        if !wanted {
            return false;
        }
        mob.memories_mut()
            .set(LOOK_TARGET, entity_tracker(item, true));
        mob.memories_mut().set(
            WALK_TARGET,
            WalkTarget {
                target: entity_tracker(item, false),
                speed: self.speed,
                close_enough: 0,
            },
        );
        true
    }
}

pub struct StayCloseToTarget<T, P> {
    target: T,
    should_run: P,
    close_enough: i32,
    too_far: i32,
    speed: f32,
}

impl<T, P> StayCloseToTarget<T, P> {
    pub fn new(
        target: T,
        should_run: P,
        close_enough: i32,
        too_far: i32,
        speed: f32,
    ) -> StayCloseToTarget<T, P> {
        StayCloseToTarget {
            target,
            should_run,
            close_enough,
            too_far,
            speed,
        }
    }
}

impl<C: BrainMob, T: ByMobMut<C, Option<PositionTracker>>, P: ByMob<C, bool>> Trigger<C>
    for StayCloseToTarget<T, P>
{
    fn conditions(&self) -> &Conditions {
        &LOOK_AND_WALK
    }

    fn run(&mut self, mob: &mut C, _time: i64) -> bool {
        let Some(target) = self.target.of_mut(mob) else {
            return false;
        };
        if !self.should_run.of(mob) {
            return false;
        }
        let Some(position) = tracker_position(mob, target) else {
            return false;
        };
        if closer_than(mob.body().position(), position, f64::from(self.too_far)) {
            return false;
        }
        mob.memories_mut().set(LOOK_TARGET, target);
        mob.memories_mut().set(
            WALK_TARGET,
            WalkTarget {
                target,
                speed: self.speed,
                close_enough: self.close_enough,
            },
        );
        true
    }
}

pub struct GoAndGiveItemsToTarget<T, W, H> {
    target: T,
    speed: f32,
    thrower: W,
    cooldown: i32,
    has_item: H,
}

impl<T, W, H> GoAndGiveItemsToTarget<T, W, H> {
    pub fn new(
        target: T,
        speed: f32,
        thrower: W,
        cooldown: i32,
        has_item: H,
    ) -> GoAndGiveItemsToTarget<T, W, H> {
        GoAndGiveItemsToTarget {
            target,
            speed,
            thrower,
            cooldown,
            has_item,
        }
    }
}

impl<T, W, H> GoAndGiveItemsToTarget<T, W, H> {
    fn can_throw<C: BrainMob>(&self, mob: &mut C) -> bool
    where
        T: ByMobMut<C, Option<PositionTracker>>,
        H: ByMob<C, bool>,
    {
        self.has_item.of(mob) && self.target.of_mut(mob).is_some()
    }
}

impl<C: BrainMob, T: ByMobMut<C, Option<PositionTracker>>, W: ItemThrower<C>, H: ByMob<C, bool>>
    Task<C> for GoAndGiveItemsToTarget<T, W, H>
{
    fn entry_condition(&self) -> &Conditions {
        &GIVE
    }

    fn check_extra_start_conditions(&mut self, mob: &mut C) -> bool {
        self.can_throw(mob)
    }

    fn can_still_use(&mut self, mob: &mut C, _time: i64) -> bool {
        self.can_throw(mob)
    }

    fn start(&mut self, mob: &mut C, _time: i64) {
        if let Some(target) = self.target.of_mut(mob) {
            let me = mob.id();
            set_walk_and_look_target_memories(mob, me, target, self.speed, GIVE_CLOSE_ENOUGH);
        }
    }

    fn tick(&mut self, mob: &mut C, _time: i64) {
        let Some(target) = self.target.of_mut(mob) else {
            return;
        };
        let Some(position) = tracker_position(mob, target) else {
            return;
        };
        let [x, _, z] = mob.body().position();
        let eye = [x, mob.body().eye_y(), z];
        let [dx, dy, dz] = [0, 1, 2].map(|axis| position[axis] - eye[axis]);
        if (dx * dx + dy * dy + dz * dz).sqrt() < THROW_REACH {
            self.thrower.throw_item(mob, position);
            mob.memories_mut()
                .set(ITEM_PICKUP_COOLDOWN_TICKS, self.cooldown);
        }
    }
}
