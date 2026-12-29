use calcite_items::hashing::{boolean, list, map, nbt, string, text};
use calcite_nbt::Tag;

use crate::encode::encode;
use crate::schema::{Field, HolderSetShape, Presence, Schema};
use crate::value::Value;

pub fn hash(schema: &Schema, value: &Value) -> u32 {
    match (schema, value) {
        (Schema::Custom(custom), _) => custom.hash(value),
        (_, Value::Bool(flag)) => boolean(*flag),
        (_, Value::Text(tag)) => text(tag),
        (Schema::Reference(reference), Value::Inline(inner)) => hash(
            reference
                .inline
                .expect("an inline holder has a direct codec"),
            inner,
        ),
        (Schema::Holders(shape), Value::List(items)) => holders(shape, items),
        (Schema::List(shape), Value::List(items)) => {
            list(items.iter().map(|item| hash(shape.element, item)))
        }
        (Schema::Compact(element), Value::List(items)) => match items.as_slice() {
            [single] => hash(element, single),
            _ => list(items.iter().map(|item| hash(element, item))),
        },
        (Schema::Map(key, element), Value::Map(entries)) => map(entries
            .iter()
            .map(|(name, item)| (nbt(&encode(key, name)), hash(element, item)))
            .collect()),
        (Schema::Record(_) | Schema::Dispatch(_), _) => map(entries(schema, value)),
        (Schema::Either(first, _), Value::First(inner)) => hash(first, inner),
        (Schema::Either(_, second), Value::Second(inner)) => hash(second, inner),
        _ => nbt(&encode(schema, value)),
    }
}

pub fn entries(schema: &Schema, value: &Value) -> Vec<(u32, u32)> {
    match (schema, value) {
        (Schema::Custom(custom), _) => custom.hash_entries(value),
        (Schema::Record(fields), Value::Record(values)) => record(fields, values),
        (Schema::Dispatch(dispatch), Value::Case(..)) => {
            let (index, body) = value.case();
            let case = &dispatch.cases[usize::from(index)];
            let mut entries = self::entries(case.body, body);
            entries.push((string(dispatch.key), string(case.name)));
            entries
        }
        (Schema::Either(first, _), Value::First(inner)) => entries(first, inner),
        (Schema::Either(_, second), Value::Second(inner)) => entries(second, inner),
        _ => tag_entries(&encode(schema, value)),
    }
}

pub fn tag_entries(tag: &Tag) -> Vec<(u32, u32)> {
    match tag {
        Tag::Compound(compound) => compound
            .iter()
            .map(|(key, value)| (string(key), nbt(value)))
            .collect(),
        _ => Vec::new(),
    }
}

fn record(fields: &[Field], values: &[Option<Value>]) -> Vec<(u32, u32)> {
    let mut hashed = Vec::new();
    for (field, value) in fields.iter().zip(values) {
        let Some(value) = value else {
            continue;
        };
        match &field.presence {
            Presence::Inline => hashed.extend(entries(field.schema, value)),
            Presence::Default(preset) | Presence::Lenient(preset) if preset.value() == *value => {}
            Presence::Filtered(preset)
                if encode(field.schema, value) == encode(field.schema, &preset.value()) => {}
            _ => hashed.push((string(field.name), hash(field.schema, value))),
        }
    }
    hashed
}

fn holders(shape: &HolderSetShape, items: &[Value]) -> u32 {
    let element = |item: &Value| match item {
        Value::Inline(inner) => hash(shape.inline, inner),
        other => nbt(&encode(&Schema::String, other)),
    };
    match (shape.always_list, items) {
        (false, [single]) => element(single),
        _ => list(items.iter().map(element)),
    }
}
