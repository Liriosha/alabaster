use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use calcite_data::{Checks, Draw, ValueFilter, draw_from, modify_value};
use calcite_items::ItemStack;
use calcite_java::json::parse_strict;
use calcite_loot::decode::LootDecoder;
use calcite_loot::{Enchanted, EntityFacts, EntityParams, LootCondition};
use calcite_random::LegacyRandom;

use super::enchanted::{damage_scene, immune_through};
use super::entities::Entity;
use super::entities::loot_facts::plain_facts;
use super::entities::mob;
use super::play::{Culprit, DamageSource};
use crate::log;
use crate::world::Level;
use crate::world::predicate_checks::EnchantedUse;

type Known = HashMap<usize, Option<&'static LootCondition>>;

static CONDITIONS: OnceLock<Mutex<Known>> = OnceLock::new();

fn decoded(json: &'static str) -> Option<&'static LootCondition> {
    let element = parse_strict(json).ok()?;
    let decoder = LootDecoder::inline(crate::game::check_loot_path);
    match decoder.predicate(&element) {
        Ok(condition) => {
            decoder.note_inline_reads();
            Some(Box::leak(Box::new(condition)))
        }
        Err(message) => {
            log::warn(&format!(
                "An enchantment requirement never holds: {message}"
            ));
            None
        }
    }
}

pub fn decode_enchantment_conditions() {
    for json in calcite_data::loot_requirements() {
        enchantment_condition(json);
    }
}

pub fn enchantment_condition(json: &'static str) -> Option<&'static LootCondition> {
    let mut known = CONDITIONS
        .get_or_init(Mutex::default)
        .lock()
        .expect("decoding a condition never panics");
    *known
        .entry(json.as_ptr() as usize)
        .or_insert_with(|| decoded(json))
}

fn enchanted(level: i32) -> EnchantedUse {
    EnchantedUse {
        enchantment: Enchanted {
            level,
            active: None,
        },
        state: None,
    }
}

pub fn culprit_facts(culprit: &Culprit) -> EntityFacts {
    culprit
        .loot_facts
        .as_deref()
        .cloned()
        .unwrap_or_else(|| culprit.facts())
}

pub fn item_holds(
    place: &Level,
    json: &'static str,
    tool: &ItemStack,
    enchantment_level: i32,
) -> bool {
    enchantment_condition(json).is_some_and(|condition| {
        place.random.draw_shared(|random| {
            place.enchanted_tool_holds(condition, tool, &enchanted(enchantment_level), random)
        })
    })
}

pub fn entity_holds(
    place: &Level,
    json: &'static str,
    (this, origin): (&EntityFacts, [f64; 3]),
    enchantment_level: i32,
) -> bool {
    let Some(condition) = enchantment_condition(json) else {
        return false;
    };
    let params = EntityParams {
        this: this.clone(),
        ..EntityParams::default()
    };
    place.random.draw_shared(|random| {
        place.enchanted_holds(
            condition,
            origin,
            &params,
            &enchanted(enchantment_level),
            random,
        )
    })
}

pub fn damage_holds(
    place: &Level,
    json: &'static str,
    (this, origin): (&EntityFacts, [f64; 3]),
    source: &DamageSource,
    enchantment_level: i32,
) -> bool {
    let Some(condition) = enchantment_condition(json) else {
        return false;
    };
    let params = EntityParams {
        this: this.clone(),
        attacker: source.causing.as_ref().map(culprit_facts),
        direct_attacker: source.direct.as_ref().map(culprit_facts),
        damage_type: Some(source.kind),
        ..EntityParams::default()
    };
    place.random.draw_shared(|random| {
        place.enchanted_holds(
            condition,
            origin,
            &params,
            &enchanted(enchantment_level),
            random,
        )
    })
}

pub struct StruckVictim<'a> {
    pub level: &'a Level,
    pub source: &'a DamageSource,
    pub kind: usize,
    pub origin: [f64; 3],
    pub facts: Option<EntityFacts>,
}

pub fn no_draws(_: Draw) -> f64 {
    unreachable!("damage immunity tests draw no values")
}

impl<'a> StruckVictim<'a> {
    pub fn of_entity(
        entity: &Entity,
        level: &'a Level,
        source: &'a DamageSource,
        reads: bool,
    ) -> Self {
        let facts = |entity: &Entity| match mob::state(entity) {
            Some(_) => mob::loot_facts(entity, level),
            None => plain_facts(entity),
        };
        StruckVictim {
            level,
            source,
            kind: entity.kind,
            origin: entity.body.position,
            facts: reads.then(|| facts(entity)),
        }
    }

    pub fn weapon_value(
        &self,
        random: &mut LegacyRandom,
        (weapon, kind): (&ItemStack, &str),
        value: f32,
    ) -> f32 {
        self.value(random, (&weapon.enchantments(), kind), value)
    }
}

impl StruckVictim<'_> {
    fn holds(&self, json: &'static str, enchantment_level: i32) -> bool {
        self.facts.as_ref().is_some_and(|facts| {
            damage_holds(
                self.level,
                json,
                (facts, self.origin),
                self.source,
                enchantment_level,
            )
        })
    }

    pub fn value(
        &self,
        random: &mut LegacyRandom,
        (enchantments, kind): (&[(u32, i32)], &str),
        value: f32,
    ) -> f32 {
        let mut filter = Checks {
            loot: |json: &'static str, enchantment_level: i32| self.holds(json, enchantment_level),
            draw: |draw| draw_from(random, draw),
        };
        modify_value(
            enchantments,
            kind,
            &damage_scene(Some(self.kind), self.source),
            &mut filter,
            value,
        )
    }

    pub fn immune(&self, worn: &[(u32, i32)]) -> bool {
        let mut filter = Checks {
            loot: |json: &'static str, enchantment_level: i32| self.holds(json, enchantment_level),
            draw: no_draws,
        };
        immune_through(
            worn,
            &damage_scene(Some(self.kind), self.source),
            &mut filter,
        )
    }
}

pub fn tool_checks<'a>(
    place: &'a Level,
    tool: &'a ItemStack,
) -> Checks<impl FnMut(&'static str, i32) -> bool + 'a, impl FnMut(Draw) -> f64 + 'a> {
    Checks {
        loot: move |json, enchantment_level| item_holds(place, json, tool, enchantment_level),
        draw: |draw| place.random.draw_shared(|random| draw_from(random, draw)),
    }
}

pub struct DrawnToolChecks<'a> {
    pub place: &'a Level,
    pub tool: &'a ItemStack,
    pub random: &'a mut LegacyRandom,
}

impl ValueFilter for DrawnToolChecks<'_> {
    fn loot(&mut self, json: &'static str, enchantment_level: i32) -> bool {
        enchantment_condition(json).is_some_and(|condition| {
            self.place.enchanted_tool_holds(
                condition,
                self.tool,
                &enchanted(enchantment_level),
                self.random,
            )
        })
    }

    fn draw(&mut self, draw: Draw) -> f64 {
        draw_from(self.random, draw)
    }
}

pub fn entity_checks<'a>(
    place: &'a Level,
    (facts, origin): (Option<EntityFacts>, [f64; 3]),
    random: &'a mut LegacyRandom,
) -> Checks<impl FnMut(&'static str, i32) -> bool + 'a, impl FnMut(Draw) -> f64 + 'a> {
    Checks {
        loot: move |json, enchantment_level| {
            facts
                .as_ref()
                .is_some_and(|facts| entity_holds(place, json, (facts, origin), enchantment_level))
        },
        draw: |draw| draw_from(random, draw),
    }
}

pub fn mob_value(
    entity: &mut crate::game::entities::Entity,
    place: &Level,
    (weapon, kind): (&ItemStack, &str),
    value: f32,
) -> f32 {
    let facts = calcite_data::reads_loot(&weapon.enchantments(), kind)
        .then(|| crate::game::entities::mob::loot_facts(entity, place));
    let scene = super::enchanted::entity_scene(entity.kind);
    let mut filter = entity_checks(place, (facts, entity.body.position), &mut entity.random);
    super::enchanted::weapon_value(weapon, kind, &scene, &mut filter, value)
}
