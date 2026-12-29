use calcite_data::{
    ConditionalHit, EntityEffect, HitRequirement, HitSubject, HitTarget, TargetedHit,
};

use super::effects::{entity_effects, values};
use super::json::{
    Json, boolean, get, id, kind, leak, list, loot_requirement, members, name, number, text,
};

pub fn target(value: Option<&Json>) -> HitTarget {
    match value.and_then(text) {
        Some("attacker") => HitTarget::Attacker,
        Some("damaging_entity") => HitTarget::DamagingEntity,
        _ => HitTarget::Victim,
    }
}

fn subject(value: Option<&Json>) -> Option<HitSubject> {
    match value.and_then(text)? {
        "this" => Some(HitSubject::This),
        "attacker" => Some(HitSubject::Attacker),
        "direct_attacker" => Some(HitSubject::DirectAttacker),
        _ => None,
    }
}

fn flag(subject: HitSubject, flag: &str, value: &Json) -> Option<HitRequirement> {
    let value = boolean(value)?;
    match flag {
        "is_flying" => Some(HitRequirement::Flying {
            subject,
            flying: value,
        }),
        "is_fall_flying" => Some(HitRequirement::FallFlying {
            subject,
            flying: value,
        }),
        "is_in_water" => Some(HitRequirement::InWater {
            subject,
            in_water: value,
        }),
        _ => None,
    }
}

fn player(subject: HitSubject, player: &Json) -> Option<HitRequirement> {
    match members(player) {
        [] => Some(HitRequirement::IsPlayer { subject }),
        [(key, modes)] if key == "gamemode" => Some(HitRequirement::GameModeIn {
            subject,
            modes: leak(list(modes).iter().filter_map(text).map(name).collect()),
        }),
        [(key, food)] if key == "food" && members(food).len() == 1 => {
            let level = get(food, "level")?;
            let bound = |key: &str| get(level, key).and_then(number).map(|bound| bound as i32);
            let (min, max) = match number(level) {
                Some(exact) => (Some(exact as i32), Some(exact as i32)),
                None => (bound("min"), bound("max")),
            };
            Some(HitRequirement::FoodLevel { subject, min, max })
        }
        _ => None,
    }
}

fn entity_part(subject: HitSubject, key: &str, value: &Json) -> Option<HitRequirement> {
    match key {
        "minecraft:vehicle" if members(value).is_empty() => {
            Some(HitRequirement::Riding { subject })
        }
        "minecraft:type_specific/player" => player(subject, value),
        "minecraft:entity_type" => text(value)
            .and_then(|entity| id("minecraft:entity_type", entity))
            .map(|entity_type| HitRequirement::EntityIs {
                subject,
                entity_type,
            }),
        "minecraft:movement" if members(value).len() == 1 => {
            let bounds = get(value, "fall_distance").filter(|bounds| members(bounds).len() == 1)?;
            get(bounds, "min")
                .and_then(number)
                .map(|min| HitRequirement::FallDistanceAtLeast { subject, min })
        }
        "minecraft:location" if members(value).len() == 1 => get(value, "can_see_sky")
            .and_then(boolean)
            .map(|sees| HitRequirement::SeesSky { subject, sees }),
        _ => None,
    }
}

fn entity(subject: HitSubject, predicate: &Json, out: &mut Vec<HitRequirement>) -> Option<()> {
    for (key, value) in members(predicate) {
        if key == "minecraft:flags" {
            for (name, value) in members(value) {
                out.push(flag(subject, name, value)?);
            }
            continue;
        }
        out.push(entity_part(subject, key, value)?);
    }
    Some(())
}

fn location(requirement: &Json) -> Option<HitRequirement> {
    let predicate = get(requirement, "predicate")?;
    let block = get(predicate, "block");
    let known = members(predicate)
        .iter()
        .all(|(key, _)| key == "block" || key == "can_see_sky")
        && block.is_some_and(|block| members(block).len() == 1);
    let tag = block
        .and_then(|block| get(block, "blocks"))
        .and_then(text)
        .and_then(|blocks| blocks.strip_prefix('#'));
    let offset = ["offsetX", "offsetY", "offsetZ"]
        .iter()
        .any(|key| get(requirement, key).is_some());
    let tag = tag.filter(|_| known && !offset)?;
    Some(HitRequirement::BlockIn {
        tag: name(tag),
        sees_sky: get(predicate, "can_see_sky").and_then(boolean),
    })
}

fn damage_source(requirement: &Json) -> Option<HitRequirement> {
    let predicate = get(requirement, "predicate")?;
    let direct = get(predicate, "is_direct")
        .and_then(boolean)
        .filter(|_| members(predicate).len() == 1)?;
    Some(HitRequirement::Direct(direct))
}

fn fast(requirement: &Json, out: &mut Vec<HitRequirement>) -> Option<()> {
    match kind(requirement)? {
        "minecraft:all_of" => {
            for term in get(requirement, "terms").map_or(&[][..], list) {
                requirements(term, out);
            }
        }
        "minecraft:weather_check" if get(requirement, "raining").is_none() => out.push(
            HitRequirement::Thundering(get(requirement, "thundering").and_then(boolean)?),
        ),
        "minecraft:entity_properties" => entity(
            subject(get(requirement, "entity"))?,
            get(requirement, "predicate")?,
            out,
        )?,
        "minecraft:inverted" => {
            let mut inner = Vec::new();
            requirements(get(requirement, "term")?, &mut inner);
            out.push(HitRequirement::Not(leak(inner)));
        }
        "minecraft:any_of" => {
            let terms = get(requirement, "terms")
                .map_or(&[][..], list)
                .iter()
                .map(|term| {
                    let mut inner = Vec::new();
                    requirements(term, &mut inner);
                    leak(inner)
                });
            out.push(HitRequirement::AnyOf(leak(terms.collect())));
        }
        "minecraft:location_check" => out.push(location(requirement)?),
        "minecraft:damage_source_properties" => out.push(damage_source(requirement)?),
        "minecraft:random_chance" => {
            let chance = get(requirement, "chance")
                .filter(|chance| kind(chance) == Some("minecraft:enchantment_level"))?;
            out.push(HitRequirement::Chance(values(chance, "amount")));
        }
        _ => return None,
    }
    Some(())
}

fn requirements(requirement: &Json, out: &mut Vec<HitRequirement>) {
    let start = out.len();
    if fast(requirement, out).is_none() {
        out.truncate(start);
        out.push(HitRequirement::Loot(loot_requirement(requirement)));
    }
}

pub fn conditional(entry: &Json) -> ConditionalHit {
    let mut effects: Vec<EntityEffect> = Vec::new();
    entity_effects(get(entry, "effect").unwrap_or(&Json::Null), &mut effects);
    let mut rules = Vec::new();
    if let Some(requirement) = get(entry, "requirements") {
        requirements(requirement, &mut rules);
    }
    ConditionalHit {
        requirements: leak(rules),
        effects: leak(effects),
    }
}

pub fn targeted(entry: &Json) -> TargetedHit {
    TargetedHit {
        enchanted: target(get(entry, "enchanted")),
        affected: target(get(entry, "affected")),
        hit: conditional(entry),
    }
}
