use calcite_registries::value::Value;

use crate::feature::defs::{BiomeFeatures, FeatureId, PlacedId};
use crate::tables::features::Features;
use crate::tables::leak;
use crate::tags::IdSet;

const INCREASED_FIRE_BURNOUT: &str = "minecraft:gameplay/increased_fire_burnout";
const CAN_PILLAGER_PATROL_SPAWN: &str = "minecraft:gameplay/can_pillager_patrol_spawn";
const BONE_MEAL_TAG: &str = "minecraft:can_spawn_from_bone_meal";
const FEATURE_REGISTRY: &str = "minecraft:worldgen/feature";

impl Features<'_, '_> {
    pub(super) fn biome(&mut self, name: &str, value: &Value) -> BiomeFeatures {
        let steps: Vec<IdSet<PlacedId>> = value
            .at(3)
            .at(1)
            .items()
            .iter()
            .map(|step| self.placed_set(step))
            .collect();
        BiomeFeatures {
            name: leak::text(name),
            steps: leak::slice(steps),
            precipitation: value.at(0).at(0).boolean(),
            increased_fire_burnout: flag(value.at(1), INCREASED_FIRE_BURNOUT, false),
            pillager_patrols: flag(value.at(1), CAN_PILLAGER_PATROL_SPAWN, true),
        }
    }
}

fn flag(attributes: &Value, name: &str, default: bool) -> bool {
    let Value::Map(entries) = attributes else {
        return default;
    };
    match entries
        .iter()
        .find(|(key, _)| key.text() == name)
        .map(|(_, entry)| entry)
    {
        Some(Value::First(plain)) => plain.boolean(),
        Some(Value::Second(modified)) => {
            modify(modified.at(0).text(), default, modified.at(1).boolean())
        }
        _ => default,
    }
}

fn modify(operation: &str, value: bool, argument: bool) -> bool {
    match operation {
        "and" => value && argument,
        "nand" => !(value && argument),
        "or" => value || argument,
        "nor" => !(value || argument),
        "xor" => value != argument,
        "xnor" => value == argument,
        _ => argument,
    }
}

pub(super) fn bone_meal_tag() -> IdSet<FeatureId> {
    IdSet::tagged(FEATURE_REGISTRY, BONE_MEAL_TAG, |id| id as FeatureId)
}
