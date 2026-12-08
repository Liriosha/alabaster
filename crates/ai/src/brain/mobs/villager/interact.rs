use calcite_java::hash_map_order;
use calcite_random::RandomSource;

use crate::brain::behavior::{Conditions, Trigger};
use crate::brain::behaviors::entity_tracker;
use crate::brain::by_mob::ByTarget;
use crate::brain::keys::{
    INTERACTION_TARGET, LOOK_TARGET, MEETING_POINT, VISIBLE_VILLAGER_BABIES, WALK_TARGET,
};
use crate::brain::kinds::MemoryKind;
use crate::brain::memory::{
    EntityRef, Memory, MemoryStatus, MemoryValue, PositionTracker, WalkTarget,
};
use crate::brain::view::{Living, Seer, visible_closest_of_kind};

use super::poi::closer_to_center_than;
use super::social::SocialView;

const SOCIALIZE_CHANCE: i32 = 100;
const SOCIALIZE_DISTANCE: f64 = 4.0;
const SOCIALIZE_REACH_SQR: f64 = 32.0;
const SOCIALIZE_SPEED: f32 = 0.3;
const TAG_CHANCE: i32 = 10;
const TAG_FLEE_TRIES: i32 = 10;
const TAG_FLEE_XZ: i32 = 20;
const TAG_FLEE_Y: i32 = 8;
const TAG_SPEED: f32 = 0.6;
const MAX_CHASERS: i32 = 5;

fn interact_with<C: Seer>(mob: &mut C, memory: Memory<EntityRef>, target: i32) {
    mob.memories_mut().set(memory, EntityRef(target));
    mob.memories_mut()
        .set(LOOK_TARGET, entity_tracker(target, true));
}

fn walk_to_entity<C: Seer>(mob: &mut C, target: i32, speed: f32, close_enough: i32) {
    mob.memories_mut().set(
        WALK_TARGET,
        WalkTarget {
            target: entity_tracker(target, false),
            speed,
            close_enough,
        },
    );
}

fn distance_sqr_to(living: &Living, position: [f64; 3]) -> f64 {
    living.glimpse.distance_to_sqr(position)
}

const LOOK_AND_INTERACT: [(MemoryKind, MemoryStatus); 3] = [
    (MemoryKind::LookTarget, MemoryStatus::Registered),
    (MemoryKind::InteractionTarget, MemoryStatus::ValueAbsent),
    (MemoryKind::VisibleMobs, MemoryStatus::ValuePresent),
];

pub struct SetLookAndInteract {
    kind: u32,
    range_sqr: i32,
}

impl SetLookAndInteract {
    pub fn new(kind: u32, range: i32) -> SetLookAndInteract {
        SetLookAndInteract {
            kind,
            range_sqr: range * range,
        }
    }
}

impl<C: Seer> Trigger<C> for SetLookAndInteract {
    fn conditions(&self) -> &Conditions {
        &LOOK_AND_INTERACT
    }

    fn run(&mut self, mob: &mut C, _time: i64) -> bool {
        let (kind, range) = (self.kind, f64::from(self.range_sqr));
        let Some(closest) = visible_closest_of_kind(mob, kind, |mob, living| {
            distance_sqr_to(living, mob.position()) <= range && living.kind == kind
        }) else {
            return false;
        };
        interact_with(mob, INTERACTION_TARGET, closest.id());
        true
    }
}

pub struct InteractWith<F> {
    kind: u32,
    range_sqr: i32,
    memory: Memory<EntityRef>,
    speed: f32,
    stop_distance: i32,
    partner: F,
    conditions: [(MemoryKind, MemoryStatus); 4],
}

impl<F> InteractWith<F> {
    pub fn new(
        kind: u32,
        range: i32,
        partner: F,
        memory: Memory<EntityRef>,
        speed: f32,
        stop_distance: i32,
    ) -> InteractWith<F> {
        let conditions = [
            (memory.kind, MemoryStatus::Registered),
            (MemoryKind::LookTarget, MemoryStatus::Registered),
            (MemoryKind::WalkTarget, MemoryStatus::ValueAbsent),
            (MemoryKind::VisibleMobs, MemoryStatus::ValuePresent),
        ];
        InteractWith {
            kind,
            range_sqr: range * range,
            memory,
            speed,
            stop_distance,
            partner,
            conditions,
        }
    }
}

impl<C: Seer, F: ByTarget<C, bool>> Trigger<C> for InteractWith<F> {
    fn conditions(&self) -> &Conditions {
        &self.conditions
    }

    fn run(&mut self, mob: &mut C, _time: i64) -> bool {
        let (kind, range) = (self.kind, f64::from(self.range_sqr));
        let partner = &self.partner;
        if !partner.of(mob, mob.me())
            || visible_closest_of_kind(mob, kind, |mob, living| {
                living.kind == kind && partner.of(mob, living.id())
            })
            .is_none()
        {
            return false;
        }
        let closest = visible_closest_of_kind(mob, kind, |mob, living| {
            distance_sqr_to(living, mob.position()) <= range
                && living.kind == kind
                && partner.of(mob, living.id())
        });
        if let Some(closest) = closest {
            interact_with(mob, self.memory, closest.id());
            walk_to_entity(mob, closest.id(), self.speed, self.stop_distance);
        }
        true
    }
}

const SOCIALIZE: [(MemoryKind, MemoryStatus); 5] = [
    (MemoryKind::WalkTarget, MemoryStatus::Registered),
    (MemoryKind::LookTarget, MemoryStatus::Registered),
    (MemoryKind::MeetingPoint, MemoryStatus::ValuePresent),
    (MemoryKind::VisibleMobs, MemoryStatus::ValuePresent),
    (MemoryKind::InteractionTarget, MemoryStatus::ValueAbsent),
];

pub struct SocializeAtBell {
    villager: u32,
}

impl SocializeAtBell {
    pub fn new(villager: u32) -> SocializeAtBell {
        SocializeAtBell { villager }
    }
}

impl<C: Seer> Trigger<C> for SocializeAtBell {
    fn conditions(&self) -> &Conditions {
        &SOCIALIZE
    }

    fn run(&mut self, mob: &mut C, _time: i64) -> bool {
        let meeting = mob
            .memories()
            .get(MEETING_POINT)
            .cloned()
            .expect("the conditions hold a meeting point");
        let villager = self.villager;
        let chosen = mob.level_random().next_int_bounded(SOCIALIZE_CHANCE) == 0
            && mob.dimension() == meeting.dimension
            && closer_to_center_than(meeting.pos, mob.position(), SOCIALIZE_DISTANCE)
            && visible_closest_of_kind(mob, villager, |_, living| living.kind == villager)
                .is_some();
        if !chosen {
            return false;
        }
        let closest = visible_closest_of_kind(mob, villager, |mob, living| {
            living.kind == villager
                && distance_sqr_to(living, mob.position()) <= SOCIALIZE_REACH_SQR
        });
        if let Some(closest) = closest {
            interact_with(mob, INTERACTION_TARGET, closest.id());
            walk_to_entity(mob, closest.id(), SOCIALIZE_SPEED, 1);
        }
        true
    }
}

const PLAY_TAG: [(MemoryKind, MemoryStatus); 4] = [
    (
        MemoryKind::VisibleVillagerBabies,
        MemoryStatus::ValuePresent,
    ),
    (MemoryKind::WalkTarget, MemoryStatus::ValueAbsent),
    (MemoryKind::LookTarget, MemoryStatus::Registered),
    (MemoryKind::InteractionTarget, MemoryStatus::Registered),
];

pub struct PlayTagWithOtherKids;

fn chasing<C: SocialView>(mob: &C, friend: i32) -> Option<i32> {
    match mob.memory_of(friend, MemoryKind::InteractionTarget) {
        Some(MemoryValue::Entity(EntityRef(target))) => Some(target),
        _ => None,
    }
}

fn someone_being_chased<C: SocialView>(mob: &C, friends: &[i32]) -> Option<i32> {
    let mut chased: Vec<(i32, i32)> = Vec::new();
    for target in friends.iter().filter_map(|&friend| chasing(mob, friend)) {
        match chased.iter_mut().find(|(known, _)| *known == target) {
            Some((_, count)) => *count += 1,
            None => chased.push((target, 1)),
        }
    }
    let hashes: Vec<i32> = chased.iter().map(|&(target, _)| target).collect();
    let mut ordered: Vec<(i32, i32)> = hash_map_order(&hashes)
        .into_iter()
        .map(|index| chased[index])
        .collect();
    ordered.sort_by_key(|&(_, count)| count);
    ordered
        .into_iter()
        .find(|&(_, count)| count > 0 && count <= MAX_CHASERS)
        .map(|(target, _)| target)
}

fn chase_kid<C: SocialView>(mob: &mut C, kid: i32) {
    interact_with(mob, INTERACTION_TARGET, kid);
    walk_to_entity(mob, kid, TAG_SPEED, 1);
}

fn flee<C: SocialView>(mob: &mut C) {
    for _ in 0..TAG_FLEE_TRIES {
        let Some(pos) = mob.land_random_pos(TAG_FLEE_XZ, TAG_FLEE_Y) else {
            continue;
        };
        if mob.is_village(pos.map(|axis| axis.floor() as i32)) {
            let target = PositionTracker::Block(pos.map(|axis| axis.floor() as i32));
            mob.memories_mut().set(
                WALK_TARGET,
                WalkTarget {
                    target,
                    speed: TAG_SPEED,
                    close_enough: 0,
                },
            );
            return;
        }
    }
}

impl<C: SocialView> Trigger<C> for PlayTagWithOtherKids {
    fn conditions(&self) -> &Conditions {
        &PLAY_TAG
    }

    fn run(&mut self, mob: &mut C, _time: i64) -> bool {
        if mob.level_random().next_int_bounded(TAG_CHANCE) != 0 {
            return false;
        }
        let friends = mob
            .memories()
            .get(VISIBLE_VILLAGER_BABIES)
            .map(|babies| babies.0.clone())
            .unwrap_or_default();
        let me = mob.me();
        if friends
            .iter()
            .any(|&friend| chasing(mob, friend) == Some(me))
        {
            flee(mob);
            return true;
        }
        if let Some(kid) = someone_being_chased(mob, &friends).or_else(|| friends.first().copied())
        {
            chase_kid(mob, kid);
        }
        true
    }
}
