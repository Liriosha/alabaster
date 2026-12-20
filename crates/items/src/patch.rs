use calcite_codec::{self as codec, DataResult};
use calcite_data::identifier;
use calcite_nbt::{Compound, Tag, write_any};
use calcite_protocol::write_varint;

use crate::components::{self, ComponentType};
use crate::decode::{Context, decode as decode_value, lookup_built_in, map_entries, pair};
use crate::to_nbt::{compound, to_nbt as value_to_nbt};
use crate::value::{Patch, Value};
use crate::write::write as write_value;

const REMOVED: char = '!';
const COMPONENT_TYPES: &str = "minecraft:data_component_type";

pub fn decode<'a>(context: &dyn Context, tag: &'a Tag, exact: bool) -> DataResult<'a, Value> {
    codec::map(tag).flat_map(|entries| {
        map_entries(
            entries,
            |key, value| entry(context, key, value, exact),
            describe,
        )
        .map(|entries| Value::Patch(collect(entries)))
    })
}

fn entry<'a>(
    context: &dyn Context,
    key: &'a str,
    value: &'a Tag,
    exact: bool,
) -> DataResult<'a, (Value, Value)> {
    let parsed = if exact {
        exact_key(key)
    } else {
        patch_key(key)
    };
    match parsed {
        DataResult::Success((id, removed)) => {
            let decoded = if removed {
                codec::map(value).map(|_| Value::Unit)
            } else {
                decode_value(context, components::component(id).schema, value)
            };
            let key = if exact {
                Value::Reference(u32::from(id))
            } else {
                Value::Choice(
                    u16::from(removed),
                    Box::new(Value::Reference(u32::from(id))),
                )
            };
            pair(DataResult::Success(key), decoded)
        }
        DataResult::Error(message, _) => {
            let text = message.render();
            DataResult::error(move || format!("{text}; {text}"))
        }
    }
}

fn patch_key(key: &str) -> DataResult<'_, (u16, bool)> {
    let (removed, name) = match key.strip_prefix(REMOVED) {
        Some(rest) => (true, rest),
        None => (false, key),
    };
    let parsed = identifier::parse(name);
    match parsed.as_deref().and_then(components::id_of) {
        Some(id) if components::component(id).persistent => DataResult::Success((id, removed)),
        Some(_) => {
            let name = parsed.unwrap_or_default();
            DataResult::error(move || format!("'{name}' is not a persistent component"))
        }
        None => {
            let name = parsed.unwrap_or_else(|| "null".to_owned());
            DataResult::error(move || format!("No component with type: '{name}'"))
        }
    }
}

fn exact_key(key: &str) -> DataResult<'_, (u16, bool)> {
    crate::decode::identifier(&Tag::String(key.to_owned()))
        .detach()
        .flat_map(|name| lookup_built_in(COMPONENT_TYPES, name.clone()).map(move |id| (id, name)))
        .flat_map(|(id, name)| {
            let id = id as u16;
            if components::component(id).persistent {
                DataResult::Success((id, false))
            } else {
                DataResult::error(move || format!("Encountered transient component {name}"))
            }
        })
}

fn key_parts(key: &Value) -> (u16, bool) {
    match key {
        Value::Reference(id) => (*id as u16, false),
        Value::Choice(removed, id) => match **id {
            Value::Reference(id) => (id as u16, *removed == 1),
            _ => unreachable!("a patch key names a component"),
        },
        _ => unreachable!("a patch key names a component"),
    }
}

fn describe(key: &Value) -> String {
    let (id, removed) = key_parts(key);
    let name = components::component(id).name;
    match key {
        Value::Reference(_) => name.to_owned(),
        _ => format!("PatchKey[type={name}, removed={removed}]"),
    }
}

fn collect(entries: Vec<(Value, Value)>) -> Patch {
    let mut patch = Patch::default();
    for (key, value) in entries {
        let (id, removed) = key_parts(&key);
        let entry = (!removed).then_some(value);
        match patch.0.iter_mut().find(|(existing, _)| *existing == id) {
            Some((_, slot)) => *slot = entry,
            None => patch.0.push((id, entry)),
        }
    }
    patch
}

pub fn write(patch: &Patch, exact: bool, out: &mut Vec<u8>) {
    let added = patch.0.iter().filter(|(_, value)| value.is_some()).count();
    write_varint(out, added as i32);
    if !exact {
        write_varint(out, (patch.0.len() - added) as i32);
    }
    for (id, value) in &patch.0 {
        if let Some(value) = value {
            write_varint(out, i32::from(*id));
            write_component(components::component(*id), value, out);
        }
    }
    for (id, value) in &patch.0 {
        if value.is_none() {
            write_varint(out, i32::from(*id));
        }
    }
}

pub fn write_component(component: &ComponentType, value: &Value, out: &mut Vec<u8>) {
    if component.nbt_on_wire {
        write_any(Some(&value_to_nbt(component.schema, value)), out);
    } else {
        write_value(component.schema, value, out);
    }
}

pub fn to_nbt(patch: &Patch) -> Tag {
    compound(
        patch
            .0
            .iter()
            .map(|(id, value)| {
                let component = components::component(*id);
                match value {
                    Some(value) => (
                        component.name.to_owned(),
                        value_to_nbt(component.schema, value),
                    ),
                    None => (
                        format!("{REMOVED}{}", component.name),
                        Tag::Compound(Compound::new()),
                    ),
                }
            })
            .collect(),
    )
}
