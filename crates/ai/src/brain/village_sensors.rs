use crate::controls::Controlled;

use super::keys::{
    GOLEM_DETECTED_RECENTLY, IS_IN_WATER, NEAREST_HOSTILE, NEAREST_LIVING_ENTITIES,
    VISIBLE_VILLAGER_BABIES,
};
use super::kinds::MemoryKind;
use super::memory::{Entities, EntityRef};
use super::sensor::Sensor;
use super::view::{BrainMob, visible_all_of_kind, visible_closest};

const GOLEM_SCAN_RATE: i32 = 200;
const GOLEM_MEMORY_TIME_TO_LIVE: i64 = 599;

pub struct IsInWaterSensor;

impl<C: BrainMob> Sensor<C> for IsInWaterSensor {
    fn requires(&self) -> Vec<MemoryKind> {
        vec![MemoryKind::IsInWater]
    }

    fn sense(&mut self, mob: &mut C) {
        let in_water = mob.in_water();
        mob.memories_mut()
            .set_or_erase(IS_IN_WATER, in_water.then_some(()));
    }
}

pub struct VillagerHostilesSensor {
    ranges: Vec<(u32, f32)>,
}

impl VillagerHostilesSensor {
    pub fn new(ranges: Vec<(u32, f32)>) -> VillagerHostilesSensor {
        VillagerHostilesSensor { ranges }
    }

    fn range_of(&self, kind: u32) -> Option<f32> {
        self.ranges
            .iter()
            .find(|(hostile, _)| *hostile == kind)
            .map(|(_, range)| *range)
    }
}

impl<C: BrainMob> Sensor<C> for VillagerHostilesSensor {
    fn requires(&self) -> Vec<MemoryKind> {
        vec![MemoryKind::NearestHostile, MemoryKind::VisibleMobs]
    }

    fn sense(&mut self, mob: &mut C) {
        if !mob.memories().has(MemoryKind::VisibleMobs) {
            mob.memories_mut().erase(MemoryKind::NearestHostile);
            return;
        }
        let origin = mob.body().position();
        let hostile = visible_closest(mob, |_, living| {
            self.range_of(living.kind).is_some_and(|range| {
                living.glimpse.distance_to_sqr(origin) <= f64::from(range * range)
            })
        });
        mob.memories_mut().set_or_erase(
            NEAREST_HOSTILE,
            hostile.map(|living| EntityRef(living.id())),
        );
    }
}

pub struct VillagerBabiesSensor {
    villager: u32,
}

impl VillagerBabiesSensor {
    pub fn new(villager: u32) -> VillagerBabiesSensor {
        VillagerBabiesSensor { villager }
    }
}

impl<C: BrainMob> Sensor<C> for VillagerBabiesSensor {
    fn requires(&self) -> Vec<MemoryKind> {
        vec![MemoryKind::VisibleVillagerBabies]
    }

    fn sense(&mut self, mob: &mut C) {
        let villager = self.villager;
        let babies = visible_all_of_kind(mob, villager, |_, living| {
            living.kind == villager && living.baby
        });
        mob.memories_mut().set(
            VISIBLE_VILLAGER_BABIES,
            Entities(babies.iter().map(|living| living.id()).collect()),
        );
    }
}

pub struct GolemSensor {
    golem: u32,
    scan_rate: i32,
}

impl GolemSensor {
    pub fn new(golem: u32) -> GolemSensor {
        GolemSensor::scanning_every(golem, GOLEM_SCAN_RATE)
    }

    pub fn scanning_every(golem: u32, scan_rate: i32) -> GolemSensor {
        GolemSensor { golem, scan_rate }
    }
}

impl<C: BrainMob> Sensor<C> for GolemSensor {
    fn scan_rate(&self) -> i32 {
        self.scan_rate
    }

    fn requires(&self) -> Vec<MemoryKind> {
        vec![MemoryKind::Mobs, MemoryKind::GolemDetectedRecently]
    }

    fn sense(&mut self, mob: &mut C) {
        check_for_nearby_golem(mob, self.golem);
    }
}

pub fn check_for_nearby_golem<C: BrainMob>(mob: &mut C, golem: u32) {
    let Some(nearby) = mob
        .memories()
        .get(NEAREST_LIVING_ENTITIES)
        .map(|nearby| nearby.0.clone())
    else {
        return;
    };
    if nearby
        .into_iter()
        .filter_map(|id| mob.living(id))
        .any(|living| living.kind == golem)
    {
        golem_detected(mob);
    }
}

pub trait GolemSummonerView: BrainMob {
    fn spawn_golem_if_needed(&mut self, villagers_needed: i32);
}

pub fn golem_detected<C: BrainMob>(mob: &mut C) {
    mob.memories_mut()
        .set_with_expiry(GOLEM_DETECTED_RECENTLY, true, GOLEM_MEMORY_TIME_TO_LIVE);
}
