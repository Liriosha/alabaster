use calcite_loot::{EntityFacts, LightningFacts, SlotItems};

use super::Game;
use super::commands::Target;
use super::enchanted::{EQUIPMENT_DROPS, wears_equipment_drops};
use super::entities::mob;
use super::entities::slot_items::entity_slots;
use super::play::{DamageSource, KillingBlow};
use calcite_random::LegacyRandom;

pub struct OwnParts {
    vehicle: Option<Box<EntityFacts>>,
    passengers: Vec<EntityFacts>,
    saved_passengers: Option<calcite_nbt::Tag>,
}

impl OwnParts {
    pub fn complete(self, facts: &mut EntityFacts) {
        if facts.vehicle.is_none() {
            facts.vehicle = self.vehicle;
        }
        if facts.passengers.is_empty() {
            facts.passengers = self.passengers;
        }
        if let (Some(saved), Some(passengers)) = (facts.saved.as_mut(), self.saved_passengers) {
            saved.insert(PASSENGERS.to_owned(), passengers);
        }
    }
}

const PASSENGERS: &str = "Passengers";

impl Game {
    pub(in crate::game) fn loot_facts(&self, target: Target) -> Option<EntityFacts> {
        let mut facts = self.related_facts(target)?;
        if let (true, Target::Player(id), Some(player)) = (
            calcite_loot::loot_reads().looking_at,
            target,
            facts.player.as_mut(),
        ) {
            player.looking_at = self.looking_at_facts(id, None);
        }
        Some(facts)
    }

    pub(in crate::game) fn with_drop_facts(
        &mut self,
        source: &DamageSource,
    ) -> Option<DamageSource> {
        let attacker = source.causing.as_ref().filter(|attacker| {
            attacker.living && wears_equipment_drops(&attacker.worn_enchantments)
        })?;
        let random = self
            .culprit_random(attacker.uuid)
            .map(|random| std::sync::Arc::new(std::sync::Mutex::new(random)));
        let reads = calcite_data::reads_loot(&attacker.worn_enchantments, EQUIPMENT_DROPS);
        let mut detailed = source.clone();
        for culprit in [detailed.causing.as_mut(), detailed.direct.as_mut()]
            .into_iter()
            .flatten()
            .filter(|_| reads)
        {
            culprit.loot_facts = self
                .target_by_uuid(culprit.uuid)
                .and_then(|target| self.loot_facts(target))
                .map(std::sync::Arc::new);
        }
        if let Some(causing) = detailed.causing.as_mut() {
            causing.drop_random = random;
        }
        Some(detailed)
    }

    fn culprit_random(&mut self, uuid: u128) -> Option<LegacyRandom> {
        match self.target_by_uuid(uuid)? {
            Target::Player(connection) => self
                .player_mut(connection)
                .map(|player| player.random().clone()),
            Target::Entity(level, id) => self.entities[level]
                .get(id)
                .map(|entity| entity.random.clone()),
        }
    }

    pub(in crate::game) fn return_drop_random(&mut self, source: &DamageSource) {
        let Some(causing) = source.causing.as_ref() else {
            return;
        };
        let Some(random) = causing.drop_random.as_ref().map(|random| {
            random
                .lock()
                .expect("a drop random is never poisoned")
                .clone()
        }) else {
            return;
        };
        match self.target_by_uuid(causing.uuid) {
            Some(Target::Player(connection)) => {
                if let Some(player) = self.player_mut(connection) {
                    *player.random() = random;
                }
            }
            Some(Target::Entity(level, id)) => {
                if let Some(entity) = self.entities[level].get_mut(id) {
                    entity.random = random;
                }
            }
            None => {}
        }
    }

    pub(in crate::game) fn full_blow(&self, blow: &KillingBlow) -> KillingBlow {
        let full = |culprit: &Option<EntityFacts>| {
            culprit.as_ref().map(|culprit| {
                self.target_by_uuid(culprit.uuid)
                    .and_then(|target| self.loot_facts(target))
                    .unwrap_or_else(|| culprit.clone())
            })
        };
        KillingBlow {
            kind: blow.kind,
            source: full(&blow.source),
            direct: full(&blow.direct),
        }
    }

    pub(super) fn related_facts(&self, target: Target) -> Option<EntityFacts> {
        let reads = calcite_loot::loot_reads();
        let mut facts = self.own_facts(target)?;
        if reads.vehicle {
            facts.vehicle = self.vehicle_facts(target).map(Box::new);
        }
        if reads.passengers {
            facts.passengers = self
                .passengers_of(target)
                .into_iter()
                .filter_map(|passenger| self.own_facts(passenger))
                .collect();
        }
        if reads.lightning {
            facts.lightning = self.lightning_facts(target).map(Box::new);
        }
        if reads.targets {
            facts.target = self
                .mob_target(target)
                .and_then(|aimed| self.own_facts(aimed))
                .map(Box::new);
        }
        Some(facts)
    }

    pub(in crate::game) fn target_slots(&self, target: Target) -> SlotItems {
        let slots = match target {
            Target::Player(id) => self.player(id).map(|player| player.slot_items()),
            Target::Entity(level, id) => self
                .entities
                .get(level)
                .and_then(|store| store.get(id))
                .map(entity_slots),
        };
        slots.unwrap_or_default()
    }

    fn own_facts(&self, target: Target) -> Option<EntityFacts> {
        let mut facts = self.view(target)?.loot_facts(&self.shared);
        if calcite_loot::loot_reads().entity_data {
            facts.saved = self.target_data(target);
        }
        Some(facts)
    }

    pub(in crate::game) fn complete_own_facts(
        &self,
        level: usize,
        id: i32,
        facts: &mut EntityFacts,
    ) {
        self.own_parts(level, id).complete(facts);
    }

    pub(in crate::game) fn own_parts(&self, level: usize, id: i32) -> OwnParts {
        let target = Target::Entity(level, id);
        let passengers = match calcite_loot::loot_reads().passengers {
            true => self
                .passengers_of(target)
                .into_iter()
                .filter_map(|passenger| self.own_facts(passenger))
                .collect(),
            false => Vec::new(),
        };
        OwnParts {
            vehicle: self.vehicle_facts(target).map(Box::new),
            passengers,
            saved_passengers: self.entities[level].passengers_tag(id),
        }
    }

    fn lightning_facts(&self, target: Target) -> Option<LightningFacts> {
        let Target::Entity(level, id) = target else {
            return None;
        };
        let store = &self.entities[level];
        let (fire, hit) = super::entities::lightning::bolt_record(store.get(id)?)?;
        let struck = hit
            .iter()
            .filter_map(|member| self.own_facts(Target::of(level, *member)))
            .collect();
        Some(LightningFacts { fire, struck })
    }

    fn level_of(&self, target: Target) -> Option<usize> {
        match target {
            Target::Player(id) => self.player(id).map(|player| player.level_index()),
            Target::Entity(level, _) => Some(level),
        }
    }

    pub(super) fn vehicle_facts(&self, target: Target) -> Option<EntityFacts> {
        let level = self.level_of(target)?;
        let vehicle = match target {
            Target::Player(id) => self.player(id)?.vehicle()?,
            Target::Entity(level, id) => self.entities[level].get(id)?.vehicle?,
        };
        let ridden = Target::Entity(level, vehicle);
        let mut facts = self.own_facts(ridden)?;
        facts.vehicle = self.vehicle_facts(ridden).map(Box::new);
        Some(facts)
    }

    fn passengers_of(&self, target: Target) -> Vec<Target> {
        let (Some(level), Target::Entity(_, id)) = (self.level_of(target), target) else {
            return Vec::new();
        };
        let store = &self.entities[level];
        let passengers = store
            .get(id)
            .map(|entity| entity.passengers.clone())
            .unwrap_or_default();
        passengers
            .into_iter()
            .filter_map(|passenger| store.member(passenger))
            .map(|member| Target::of(level, member))
            .collect()
    }

    pub(in crate::game) fn mob_target(&self, target: Target) -> Option<Target> {
        let Target::Entity(level, id) = target else {
            return None;
        };
        let store = &self.entities[level];
        let aimed = mob::state(store.get(id)?)?.target?;
        store.member(aimed).map(|member| Target::of(level, member))
    }
}
