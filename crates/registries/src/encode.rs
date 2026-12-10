use calcite_nbt::{Compound, Tag};

use crate::schema::{Dispatch, Field, HolderSetShape, Presence, Schema};
use crate::value::Value;

pub fn encode(schema: &Schema, value: &Value) -> Tag {
    match (schema, value) {
        (Schema::Custom(custom), _) => custom.encode(value),
        (Schema::Unit, _) => Tag::Compound(Compound::new()),
        (_, Value::Bool(flag)) => Tag::Byte(i8::from(*flag)),
        (_, Value::Int(number)) => Tag::Int(*number),
        (_, Value::Long(number)) => Tag::Long(*number),
        (_, Value::Float(number)) => Tag::Float(*number),
        (_, Value::Double(number)) => Tag::Double(*number),
        (_, Value::String(text) | Value::Reference(text)) => Tag::String(text.clone()),
        (_, Value::Text(tag) | Value::Nbt(tag)) => tag.clone(),
        (Schema::Reference(reference), Value::Inline(inner)) => encode(
            reference
                .inline
                .expect("an inline holder has a direct codec"),
            inner,
        ),
        (_, Value::TagSet(tag)) => Tag::String(format!("#{tag}")),
        (_, Value::Direct(items)) => compact(items, |item| encode(&Schema::String, item)),
        (Schema::Holders(shape), Value::List(items)) => holders(shape, items),
        (Schema::List(shape), Value::List(items)) => list(
            items
                .iter()
                .map(|item| encode(shape.element, item))
                .collect(),
        ),
        (Schema::Compact(element), Value::List(items)) => {
            compact(items, |item| encode(element, item))
        }
        (Schema::Map(key, value), Value::Map(entries)) => Tag::Compound(
            entries
                .iter()
                .map(|(name, item)| (map_key(key, name), encode(value, item)))
                .collect(),
        ),
        (Schema::Record(fields), Value::Record(values)) => Tag::Compound(record(fields, values)),
        (Schema::Either(first, _), Value::First(inner)) => encode(first, inner),
        (Schema::Either(_, second), Value::Second(inner)) => encode(second, inner),
        (Schema::Dispatch(dispatch), Value::Case(..)) => Tag::Compound(dispatched(dispatch, value)),
        _ => panic!("a decoded value always matches its schema: {value:?}"),
    }
}

fn compact(items: &[Value], element: impl Fn(&Value) -> Tag) -> Tag {
    match items {
        [single] => element(single),
        _ => list(items.iter().map(element).collect()),
    }
}

pub fn list(items: Vec<Tag>) -> Tag {
    Tag::List(items)
}

fn map_key(schema: &Schema, key: &Value) -> String {
    match encode(schema, key) {
        Tag::String(text) => text,
        other => panic!("map keys encode as strings, not {other:?}"),
    }
}

fn record(fields: &[Field], values: &[Option<Value>]) -> Compound {
    let mut compound = Compound::new();
    for (field, value) in fields.iter().zip(values) {
        let Some(value) = value else {
            continue;
        };
        match &field.presence {
            Presence::Inline => merge(&mut compound, encode(field.schema, value)),
            Presence::Default(preset) | Presence::Lenient(preset) if preset.value() == *value => {}
            Presence::Filtered(preset) => {
                let encoded = encode(field.schema, value);
                if encoded != encode(field.schema, &preset.value()) {
                    compound.insert(field.name.to_owned(), encoded);
                }
            }
            _ => {
                compound.insert(field.name.to_owned(), encode(field.schema, value));
            }
        }
    }
    compound
}

fn dispatched(dispatch: &Dispatch, value: &Value) -> Compound {
    let (index, body) = value.case();
    let case = &dispatch.cases[usize::from(index)];
    let mut compound = Compound::new();
    merge(&mut compound, encode(case.body, body));
    compound.insert(dispatch.key.to_owned(), Tag::String(case.name.to_owned()));
    compound
}

fn merge(compound: &mut Compound, tag: Tag) {
    if let Tag::Compound(inner) = tag {
        for (key, value) in inner.iter() {
            compound.insert(key.to_owned(), value.clone());
        }
    }
}

fn holders(shape: &HolderSetShape, items: &[Value]) -> Tag {
    let element = |item: &Value| match item {
        Value::Inline(inner) => encode(shape.inline, inner),
        other => encode(&Schema::String, other),
    };
    match (shape.always_list, items) {
        (false, [single]) => element(single),
        _ => list(items.iter().map(element).collect()),
    }
}
