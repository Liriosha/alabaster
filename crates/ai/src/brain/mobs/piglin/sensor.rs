use crate::brain::ManhattanBox;
use crate::brain::behaviors::mob_can_attack;
use crate::brain::keys::{
    NEAREST_LIVING_ENTITIES, NEAREST_REPELLENT, VISIBLE_ADULT_HOGLIN_COUNT,
    VISIBLE_ADULT_PIGLIN_COUNT,
};
use crate::brain::kinds::MemoryKind;
use crate::brain::memory::{Entities, EntityRef};
use crate::brain::sensor::Sensor;
use crate::brain::view::visible_all;

use super::super::hoglin::{Kin, REPELLENT_RANGE};
use super::{
    NEARBY_ADULT_PIGLINS, NEAREST_PLAYER_HOLDING_WANTED_ITEM,
    NEAREST_TARGETABLE_PLAYER_NOT_WEARING_GOLD, NEAREST_VISIBLE_ADULT_PIGLINS,
    NEAREST_VISIBLE_BABY_HOGLIN, NEAREST_VISIBLE_HUNTABLE_HOGLIN, NEAREST_VISIBLE_NEMESIS,
    NEAREST_VISIBLE_ZOMBIFIED, PiglinView, is_zombified,
};

pub struct PiglinSpecificSensor;

#[derive(Default)]
struct Sighting {
    nemesis: Option<i32>,
    huntable_hoglin: Option<i32>,
    baby_hoglin: Option<i32>,
    baby_piglin: Option<i32>,
    zombified: Option<i32>,
    player_not_wearing_gold: Option<i32>,
    player_holding_wanted_item: Option<i32>,
    adult_hoglins: i32,
    adult_piglins: Vec<i32>,
}

impl<C: PiglinView> Sensor<C> for PiglinSpecificSensor {
    fn requires(&self) -> Vec<MemoryKind> {
        vec![
            MemoryKind::VisibleMobs,
            MemoryKind::Mobs,
            MemoryKind::NearestVisibleNemesis,
            MemoryKind::NearestTargetablePlayerNotWearingGold,
            MemoryKind::NearestPlayerHoldingWantedItem,
            MemoryKind::NearestVisibleHuntableHoglin,
            MemoryKind::NearestVisibleBabyHoglin,
            MemoryKind::NearestVisibleAdultPiglins,
            MemoryKind::NearbyAdultPiglins,
            MemoryKind::VisibleAdultPiglinCount,
            MemoryKind::VisibleAdultHoglinCount,
            MemoryKind::NearestRepellent,
        ]
    }

    fn sense(&mut self, mob: &mut C) {
        let (horizontal, vertical) = REPELLENT_RANGE;
        let repellent = ManhattanBox::new(mob.block_position(), horizontal, vertical, horizontal)
            .find(|&block| mob.repels(block));
        mob.memories_mut()
            .set_or_erase(NEAREST_REPELLENT, repellent);
        let mut seen = Sighting::default();
        for living in visible_all(mob, |_, _| true) {
            let id = living.id();
            match mob.kin(living.kind) {
                Kin::Hoglin if living.baby => {
                    seen.baby_hoglin.get_or_insert(id);
                }
                Kin::Hoglin => {
                    seen.adult_hoglins += 1;
                    if seen.huntable_hoglin.is_none() && mob.huntable(id) {
                        seen.huntable_hoglin = Some(id);
                    }
                }
                Kin::PiglinBrute => seen.adult_piglins.push(id),
                Kin::Piglin if living.baby => {
                    seen.baby_piglin.get_or_insert(id);
                }
                Kin::Piglin => seen.adult_piglins.push(id),
                _ if mob.combatant(id).is_some_and(|combatant| combatant.player) => {
                    if seen.player_not_wearing_gold.is_none()
                        && !mob.wears_safe_armor(id)
                        && mob_can_attack(mob, id)
                    {
                        seen.player_not_wearing_gold = Some(id);
                    }
                    if seen.player_holding_wanted_item.is_none()
                        && !living.spectator
                        && mob.holds_loved_item(id)
                    {
                        seen.player_holding_wanted_item = Some(id);
                    }
                }
                Kin::Nemesis if seen.nemesis.is_none() => seen.nemesis = Some(id),
                kin => {
                    if seen.zombified.is_none() && is_zombified(kin) {
                        seen.zombified = Some(id);
                    }
                }
            }
        }
        let nearby = nearby_adult_piglins(mob);
        let entity = |id: Option<i32>| id.map(EntityRef);
        let memories = mob.memories_mut();
        memories.set_or_erase(NEAREST_VISIBLE_NEMESIS, entity(seen.nemesis));
        memories.set_or_erase(
            NEAREST_VISIBLE_HUNTABLE_HOGLIN,
            entity(seen.huntable_hoglin),
        );
        memories.set_or_erase(NEAREST_VISIBLE_BABY_HOGLIN, entity(seen.baby_hoglin));
        memories.set_or_erase(NEAREST_VISIBLE_ZOMBIFIED, entity(seen.zombified));
        memories.set_or_erase(
            NEAREST_TARGETABLE_PLAYER_NOT_WEARING_GOLD,
            entity(seen.player_not_wearing_gold),
        );
        memories.set_or_erase(
            NEAREST_PLAYER_HOLDING_WANTED_ITEM,
            entity(seen.player_holding_wanted_item),
        );
        memories.set(NEARBY_ADULT_PIGLINS, Entities(nearby));
        let count = seen.adult_piglins.len() as i32;
        memories.set(NEAREST_VISIBLE_ADULT_PIGLINS, Entities(seen.adult_piglins));
        memories.set(VISIBLE_ADULT_PIGLIN_COUNT, count);
        memories.set(VISIBLE_ADULT_HOGLIN_COUNT, seen.adult_hoglins);
    }
}

pub(super) fn nearby_adult_piglins<C: PiglinView>(mob: &C) -> Vec<i32> {
    let nearby = mob
        .memories()
        .get(NEAREST_LIVING_ENTITIES)
        .map(|found| found.0.clone())
        .unwrap_or_default();
    nearby
        .into_iter()
        .filter(|&id| {
            mob.living(id).is_some_and(|living| {
                !living.baby && matches!(mob.kin(living.kind), Kin::Piglin | Kin::PiglinBrute)
            })
        })
        .collect()
}
