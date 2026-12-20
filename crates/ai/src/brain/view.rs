use crate::combat::CombatView;
use crate::mob::Glimpse;
use crate::targeting::Targeting;

use super::behavior::BrainView;
use super::keys::{ATTACK_TARGET, NEAREST_VISIBLE_LIVING_ENTITIES};
use super::kinds::MemoryKind;
use super::memory::{EntityRef, Hurt, MemoryValue, PositionTracker};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Category {
    Monster,
    Creature,
    Ambient,
    Axolotls,
    UndergroundWaterCreature,
    WaterCreature,
    WaterAmbient,
    Misc,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Living {
    pub glimpse: Glimpse,
    pub kind: u32,
    pub category: Category,
    pub seen_by_anyone: bool,
    pub visibility: f64,
    pub spectator: bool,
    pub eye_height: f64,
    pub baby: bool,
    pub panicking: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DamageTag {
    PanicCauses,
    PanicEnvironmentalCauses,
}

impl Living {
    pub fn id(&self) -> i32 {
        self.glimpse.id
    }

    pub fn eye_position(&self) -> [f64; 3] {
        let [x, y, z] = self.glimpse.position;
        [x, y + self.eye_height, z]
    }
}

pub trait BrainBody: BrainView {
    fn position(&self) -> [f64; 3];

    fn block_position(&self) -> [i32; 3] {
        self.position().map(|axis| axis.floor() as i32)
    }

    fn baby(&self) -> bool;

    fn dimension(&self) -> String;
}

pub trait Seer: BrainBody {
    fn me(&self) -> i32;

    fn remember_for(&mut self, other: i32, kind: MemoryKind, value: Option<MemoryValue>);

    fn living(&self, id: i32) -> Option<Living>;

    fn position_of(&self, id: i32) -> Option<[f64; 3]> {
        self.living(id).map(|living| living.glimpse.position)
    }

    fn kind_of(&self, id: i32) -> Option<u32> {
        self.living(id).map(|living| living.kind)
    }

    fn has_passenger(&self, id: i32) -> bool;

    fn sees(&mut self, target: &Living) -> bool;
}

pub trait BrainMob: Seer + CombatView {
    fn kind(&self) -> u32;

    fn damage_is(&self, damage_type: u32, tag: DamageTag) -> bool;

    fn panic_water(&self) -> Option<[i32; 3]>;

    fn tempting(&self, item: u32) -> bool;

    fn followable_friendly(&self, _kind: u32) -> bool {
        false
    }

    fn holding_usable_ranged_weapon(&self) -> bool;

    fn ranged_weapon_range(&self) -> Option<i32>;

    fn living_by_uuid(&self, uuid: u128) -> Option<(Living, bool)>;

    fn forgive_dead_players(&self) -> bool;

    fn sensor_range(&self) -> f64;

    fn living_near(&self, inflate: f64) -> Vec<i32>;

    fn last_damage(&self) -> Option<Hurt>;

    fn path_to_block(&mut self, target: [i32; 3], accuracy: i32) -> Option<bool>;

    fn path_to_point(&mut self, target: [f64; 3], accuracy: i32) -> Option<bool>;

    fn follow_found_path(&mut self, speed: f64) -> bool;

    fn path_id(&self) -> Option<u64>;

    fn found_path_id(&self) -> Option<u64>;

    fn remember_path(&mut self, id: Option<u64>);

    fn navigation_stuck(&self) -> bool;

    fn fluid_at(&self, block: [i32; 3]) -> bool;
}

pub fn targetable<C: BrainMob>(mob: &mut C, target: &Living) -> bool {
    let attacking = mob
        .memories()
        .is_value(ATTACK_TARGET, &EntityRef(target.id()));
    let mut conditions = Targeting::non_combat().range(mob.sensor_range());
    if attacking {
        conditions = conditions.ignore_invisibility_testing();
    }
    conditions.test(
        mob,
        &target.glimpse,
        target.seen_by_anyone,
        target.visibility,
    )
}

fn visible_one<C: Seer>(mob: &mut C, target: &Living) -> bool {
    if let Some(tested) = mob
        .memories()
        .get(NEAREST_VISIBLE_LIVING_ENTITIES)
        .and_then(|visible| visible.tested(target.id()))
    {
        return tested;
    }
    let visible = mob.sees(target);
    if let Some(memory) = mob.memories_mut().get_mut(NEAREST_VISIBLE_LIVING_ENTITIES) {
        memory.remember(target.id(), visible);
    }
    visible
}

pub fn visible_closest<C: Seer>(
    mob: &mut C,
    filter: impl Fn(&mut C, &Living) -> bool,
) -> Option<Living> {
    closest_visible(mob, None, filter)
}

pub fn visible_closest_of_kind<C: Seer>(
    mob: &mut C,
    kind: u32,
    filter: impl Fn(&mut C, &Living) -> bool,
) -> Option<Living> {
    closest_visible(mob, Some(kind), filter)
}

fn closest_visible<C: Seer>(
    mob: &mut C,
    kind: Option<u32>,
    filter: impl Fn(&mut C, &Living) -> bool,
) -> Option<Living> {
    let nearby = mob
        .memories()
        .get(NEAREST_VISIBLE_LIVING_ENTITIES)?
        .nearby
        .clone();
    for id in nearby {
        if kind.is_some_and(|kind| mob.kind_of(id) != Some(kind)) {
            continue;
        }
        let Some(living) = mob.living(id) else {
            continue;
        };
        if filter(mob, &living) && visible_one(mob, &living) {
            return Some(living);
        }
    }
    None
}

pub fn visible_all<C: Seer>(mob: &mut C, filter: impl Fn(&mut C, &Living) -> bool) -> Vec<Living> {
    all_visible(mob, None, filter)
}

pub fn visible_all_of_kind<C: Seer>(
    mob: &mut C,
    kind: u32,
    filter: impl Fn(&mut C, &Living) -> bool,
) -> Vec<Living> {
    all_visible(mob, Some(kind), filter)
}

fn all_visible<C: Seer>(
    mob: &mut C,
    kind: Option<u32>,
    filter: impl Fn(&mut C, &Living) -> bool,
) -> Vec<Living> {
    let Some(nearby) = mob
        .memories()
        .get(NEAREST_VISIBLE_LIVING_ENTITIES)
        .map(|visible| visible.nearby.clone())
    else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for id in nearby {
        if kind.is_some_and(|kind| mob.kind_of(id) != Some(kind)) {
            continue;
        }
        let Some(living) = mob.living(id) else {
            continue;
        };
        if filter(mob, &living) && visible_one(mob, &living) {
            found.push(living);
        }
    }
    found
}

pub fn is_visible<C: Seer>(mob: &mut C, id: i32) -> bool {
    let listed = mob
        .memories()
        .get(NEAREST_VISIBLE_LIVING_ENTITIES)
        .is_some_and(|visible| visible.nearby.contains(&id));
    listed
        && mob
            .living(id)
            .is_some_and(|living| visible_one(mob, &living))
}

pub fn tracker_position<C: BrainMob>(mob: &C, tracker: PositionTracker) -> Option<[f64; 3]> {
    match tracker {
        PositionTracker::Block(block) => Some(block.map(|axis| f64::from(axis) + 0.5)),
        PositionTracker::Point(point) => Some(point),
        PositionTracker::Entity {
            id,
            track_eye_height,
            ..
        } => {
            let living = mob.living(id);
            let glimpse = living
                .map(|living| living.glimpse)
                .or_else(|| mob.glimpse(id))?;
            let lift = if track_eye_height {
                glimpse.eye_y - glimpse.position[1]
            } else {
                0.0
            };
            let [x, y, z] = glimpse.position;
            Some([x, y + lift, z])
        }
    }
}

pub fn tracker_block<C: BrainMob>(mob: &C, tracker: PositionTracker) -> Option<[i32; 3]> {
    match tracker {
        PositionTracker::Block(block) => Some(block),
        PositionTracker::Point(point) => Some(point.map(|axis| axis.floor() as i32)),
        PositionTracker::Entity {
            id,
            target_eye_height,
            ..
        } => {
            let glimpse = mob
                .living(id)
                .map(|living| living.glimpse)
                .or_else(|| mob.glimpse(id))?;
            let [x, y, z] = glimpse.position;
            let y = if target_eye_height { glimpse.eye_y } else { y };
            Some([x, y, z].map(|axis| axis.floor() as i32))
        }
    }
}

pub fn tracker_visible<C: BrainMob>(mob: &mut C, tracker: PositionTracker) -> bool {
    let PositionTracker::Entity { id, .. } = tracker else {
        return true;
    };
    match mob.living(id) {
        None => mob.glimpse(id).is_some(),
        Some(living) if !living.glimpse.alive => false,
        Some(_) => is_visible(mob, id),
    }
}
