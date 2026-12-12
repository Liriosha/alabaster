use calcite_data::{FloatProvider, LevelValue};
use calcite_java::json::JsonElement;

pub type Json = JsonElement;

pub fn get<'a>(value: &'a Json, key: &str) -> Option<&'a Json> {
    value.get(key)
}

pub fn text(value: &Json) -> Option<&str> {
    value.as_str()
}

pub fn number(value: &Json) -> Option<f64> {
    match value {
        JsonElement::Number(digits) => digits.parse().ok(),
        _ => None,
    }
}

pub fn float(value: &Json) -> f32 {
    number(value).unwrap_or(0.0) as f32
}

pub fn boolean(value: &Json) -> Option<bool> {
    match value {
        JsonElement::Bool(flag) => Some(*flag),
        _ => None,
    }
}

pub fn list(value: &Json) -> &[Json] {
    value.elements().unwrap_or(&[])
}

pub fn listed(value: &Json) -> Vec<&Json> {
    match value.elements() {
        Some(items) => items.iter().collect(),
        None => vec![value],
    }
}

pub fn members(value: &Json) -> &[(String, Json)] {
    value.members().unwrap_or(&[])
}

pub fn kind(value: &Json) -> Option<&str> {
    get(value, "type").and_then(text)
}

pub fn leak<T>(items: Vec<T>) -> &'static [T] {
    Box::leak(items.into_boxed_slice())
}

pub fn leak_one<T>(item: T) -> &'static T {
    Box::leak(Box::new(item))
}

pub fn name(text: &str) -> &'static str {
    Box::leak(text.to_owned().into_boxed_str())
}

pub fn loot_requirement(requirement: &Json) -> &'static str {
    calcite_data::note_loot_requirement(name(&requirement.to_string()))
}

pub fn id(registry: &str, entry: &str) -> Option<u32> {
    calcite_data::registry(registry)
        .and_then(|known| known.id_of(entry))
        .map(|id| id as u32)
}

pub fn offset(value: &Json) -> [i32; 3] {
    let axes = get(value, "offset").map_or(&[][..], list);
    std::array::from_fn(|axis| axes.get(axis).and_then(number).unwrap_or(0.0) as i32)
}

pub fn level_value(value: &Json) -> LevelValue {
    if let Some(constant) = number(value) {
        return LevelValue::Constant(constant as f32);
    }
    let field = |key: &str| get(value, key).map_or(0.0, float);
    let inner =
        |key: &str| leak_one(get(value, key).map_or(LevelValue::Constant(0.0), level_value));
    match kind(value) {
        Some("minecraft:linear") => LevelValue::Linear {
            base: field("base"),
            per_level_above_first: field("per_level_above_first"),
        },
        Some("minecraft:levels_squared") => LevelValue::LevelsSquared {
            added: field("added"),
        },
        Some("minecraft:lookup") => LevelValue::Lookup {
            values: leak(
                get(value, "values")
                    .map_or(&[][..], list)
                    .iter()
                    .map(float)
                    .collect(),
            ),
            fallback: inner("fallback"),
        },
        Some("minecraft:clamped") => LevelValue::Clamped {
            value: inner("value"),
            min: field("min"),
            max: field("max"),
        },
        Some("minecraft:fraction") => LevelValue::Fraction {
            numerator: inner("numerator"),
            denominator: inner("denominator"),
        },
        _ => LevelValue::Exponent {
            base: inner("base"),
            power: inner("power"),
        },
    }
}

pub fn float_provider(value: &Json) -> Option<FloatProvider> {
    if let Some(constant) = number(value) {
        return Some(FloatProvider::Constant(constant as f32));
    }
    let field = |key: &str| get(value, key).map_or(0.0, float);
    match kind(value) {
        Some("minecraft:uniform") => Some(FloatProvider::Uniform(
            field("min_inclusive"),
            field("max_exclusive"),
        )),
        Some("minecraft:constant") => Some(FloatProvider::Constant(field("value"))),
        Some("minecraft:clamped_normal") => Some(FloatProvider::ClampedNormal {
            mean: field("mean"),
            deviation: field("deviation"),
            min: field("min"),
            max: field("max"),
        }),
        Some("minecraft:trapezoid") => Some(FloatProvider::Trapezoid {
            min: field("min"),
            max: field("max"),
            plateau: field("plateau"),
        }),
        _ => None,
    }
}

pub fn holder_set(value: &Json, registry: &str) -> calcite_data::HolderSet {
    if let Some(tag) = text(value).and_then(|text| text.strip_prefix('#')) {
        return calcite_data::HolderSet::Tag(name(tag));
    }
    calcite_data::HolderSet::Direct(leak(
        listed(value)
            .into_iter()
            .filter_map(|entry| id(registry, text(entry)?))
            .collect(),
    ))
}
