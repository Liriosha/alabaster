use calcite_nbt::{Compound, Tag};

use super::spawn_equipment::EquipmentTable;
use super::spawn_rules::LightLimits;
use super::spawner::spawn_data;
use super::trial_config::{Read, failed, non_negative_int, required, settled, weighted_entry};

const DATA: &str = "data";
const WEIGHT: &str = "weight";
const ENTITY: &str = "entity";
const CUSTOM_SPAWN_RULES: &str = "custom_spawn_rules";
const EQUIPMENT: &str = "equipment";

pub fn potentials(tag: &Tag) -> Read<Tag> {
    let Tag::List(entries) = tag else {
        return failed(format!("Not a list: {tag}"));
    };
    let mut kept = Vec::new();
    let mut errors = Vec::new();
    for entry in entries {
        match potential(entry) {
            Ok(entry) => kept.push(entry),
            Err((partial, message)) => {
                errors.push(message);
                kept.extend(partial);
            }
        }
    }
    settled(Some(Tag::List(kept)), &errors)
}

fn potential(tag: &Tag) -> Read<Tag> {
    let Tag::Compound(entry) = tag else {
        return failed(format!("Not a map: {tag}"));
    };
    let mut errors = Vec::new();
    let data = match entry.get(DATA).map(spawn_entry) {
        None => {
            errors.push(format!("No key {DATA} in MapLike[{entry}]"));
            None
        }
        Some(Ok(data)) => Some(data),
        Some(Err((partial, message))) => {
            errors.push(message);
            partial
        }
    };
    let weight = required(entry, WEIGHT, &mut errors, non_negative_int);
    settled(
        data.zip(weight)
            .map(|(data, weight)| weighted_entry(Tag::Compound(data), weight)),
        &errors,
    )
}

fn spawn_entry(tag: &Tag) -> Read<Compound> {
    let Tag::Compound(data) = tag else {
        return failed(format!("Not a map: {tag}"));
    };
    let mut errors = Vec::new();
    match data.get(ENTITY) {
        None => errors.push(format!("No key {ENTITY} in MapLike[{data}]")),
        Some(Tag::Compound(_)) => {}
        Some(other) => errors.push(format!("Not a compound tag: {other}")),
    }
    errors.extend(
        data.get(CUSTOM_SPAWN_RULES)
            .map(|rules| LightLimits::decode(rules).1)
            .unwrap_or_default(),
    );
    errors.extend(
        data.get(EQUIPMENT)
            .map(|equipment| EquipmentTable::decode(equipment).1)
            .unwrap_or_default(),
    );
    settled(spawn_data(data), &errors)
}
