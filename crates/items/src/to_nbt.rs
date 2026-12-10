use calcite_nbt::{Compound, Tag};

use crate::patch;
use crate::registries;
use crate::schema::{Presence, Schema};
use crate::value::Value;
use crate::write::reference;

pub fn to_nbt(schema: &Schema, value: &Value) -> Tag {
    match (schema, value) {
        (Schema::Unit, _) => Tag::Compound(Compound::new()),
        (Schema::Bool, Value::Bool(value)) => Tag::Byte(i8::from(*value)),
        (Schema::Int { .. }, Value::Int(value)) => Tag::Int(*value),
        (Schema::UnsignedByte, Value::Int(value)) => Tag::Byte(*value as i8),
        (Schema::Long, Value::Long(value)) => Tag::Long(*value),
        (Schema::Float(_), Value::Float(value)) => Tag::Float(*value),
        (Schema::Double, Value::Double(value)) => Tag::Double(*value),
        (Schema::String { .. } | Schema::Identifier, Value::String(text)) => {
            Tag::String(text.clone())
        }
        (
            Schema::Compound {
                flattened_first: true,
            },
            Value::Nbt(tag),
        ) => Tag::String(tag.to_string()),
        (Schema::Text | Schema::Compound { .. }, Value::Nbt(tag)) => tag.clone(),
        (Schema::Ints { .. }, Value::List(values)) => Tag::IntArray(
            values
                .iter()
                .map(|value| match value {
                    Value::Int(value) => *value,
                    _ => unreachable!("an int list holds only ints"),
                })
                .collect(),
        ),
        (Schema::Item, Value::Reference(id)) => name("minecraft:item", *id),
        (
            Schema::Reference { registry, .. } | Schema::Holder { registry, .. },
            Value::Reference(id),
        ) => name(registry, *id),
        (Schema::Holder { inline, .. }, Value::Inline(value)) => to_nbt(inline, value),
        (Schema::HolderSet { .. }, Value::Named(tag)) => Tag::String(format!("#{tag}")),
        (Schema::HolderSet { registry }, Value::List(entries)) => match entries.as_slice() {
            [single] => name(registry, reference(single)),
            _ => Tag::List(
                entries
                    .iter()
                    .map(|entry| name(registry, reference(entry)))
                    .collect(),
            ),
        },
        (Schema::Enum(names, _), Value::Enum(index)) => {
            Tag::String(names[*index as usize].0.to_owned())
        }
        (Schema::CompactList(shape), Value::List(values)) if values.len() == 1 => {
            to_nbt(shape.element, &values[0])
        }
        (Schema::List(shape) | Schema::CompactList(shape), Value::List(values)) => Tag::List(
            values
                .iter()
                .map(|value| to_nbt(shape.element, value))
                .collect(),
        ),
        (
            Schema::Map {
                key,
                value: element,
            },
            Value::Map(entries),
        ) => compound(
            entries
                .iter()
                .map(|(entry_key, entry_value)| {
                    (key_string(key, entry_key), to_nbt(element, entry_value))
                })
                .collect(),
        ),
        (Schema::Record(_), Value::Record(_)) => compound(record_entries(schema, value)),
        (
            Schema::Either {
                first,
                tagged: false,
                ..
            },
            value,
        ) => to_nbt(first, value),
        (Schema::Either { first, second, .. }, Value::Choice(side, value)) => {
            to_nbt(if *side == 0 { first } else { second }, value)
        }
        (
            Schema::Legacy { inner, .. }
            | Schema::Checked { inner, .. }
            | Schema::Lift { inner, .. },
            value,
        ) => to_nbt(inner, value),
        (Schema::Dispatch { key, cases, .. }, Value::Choice(index, value)) => {
            let case = &cases[*index as usize];
            let mut entries = record_entries(case.body, value);
            entries.push(((*key).to_owned(), Tag::String(case.name.to_owned())));
            compound(entries)
        }
        (Schema::Components { .. }, Value::Patch(components)) => patch::to_nbt(components),
        (Schema::Custom(custom), value) => custom.to_nbt(value),
        _ => unreachable!("an item value does not match the schema it was decoded with"),
    }
}

pub fn compound(entries: Vec<(String, Tag)>) -> Tag {
    let mut compound = Compound::new();
    for (key, tag) in entries {
        compound.insert(key, tag);
    }
    Tag::Compound(compound.into_java_order())
}

pub fn name(registry: &str, id: u32) -> Tag {
    Tag::String(registries::name_of(registry, id).to_owned())
}

fn key_string(schema: &Schema, key: &Value) -> String {
    match to_nbt(schema, key) {
        Tag::String(text) => text,
        _ => unreachable!("map keys encode as strings"),
    }
}

fn record_entries(schema: &Schema, value: &Value) -> Vec<(String, Tag)> {
    let (Schema::Record(fields), Value::Record(values)) = (schema, value) else {
        return match to_nbt(schema, value) {
            Tag::Compound(compound) => compound
                .iter()
                .map(|(key, tag)| (key.to_owned(), tag.clone()))
                .collect(),
            _ => unreachable!("inlined values encode as compounds"),
        };
    };
    let mut entries = Vec::with_capacity(fields.len());
    for (field, value) in fields.iter().zip(values) {
        let written = match &field.presence {
            Presence::Optional | Presence::Lenient => !value.is_absent(),
            Presence::Default(preset) | Presence::LenientDefault(preset) => {
                *value != preset.value()
            }
            Presence::Required | Presence::Always(_) | Presence::Fallback(_) | Presence::Inline => {
                true
            }
        };
        if !written {
            continue;
        }
        if matches!(field.presence, Presence::Inline) {
            entries.extend(record_entries(field.schema, value));
        } else {
            entries.push((field.name.to_owned(), to_nbt(field.schema, value)));
        }
    }
    entries
}
