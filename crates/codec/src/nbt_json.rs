use calcite_java::json::JsonElement;
use calcite_java::{double_to_string, float_to_string};
use calcite_nbt::Tag;

use crate::json::{from_nbt_texts, members_key, node_key};

fn number(text: String) -> JsonElement {
    JsonElement::Number(text)
}

pub fn convert(tag: &Tag) -> JsonElement {
    match tag {
        Tag::Byte(value) => number(value.to_string()),
        Tag::Short(value) => number(value.to_string()),
        Tag::Int(value) => number(value.to_string()),
        Tag::Long(value) => number(value.to_string()),
        Tag::Float(value) => number(float_to_string(*value)),
        Tag::Double(value) => number(double_to_string(*value)),
        Tag::String(text) => JsonElement::String(text.clone()),
        Tag::ByteArray(values) => JsonElement::Array(
            values
                .iter()
                .map(|value| number(value.to_string()))
                .collect(),
        ),
        Tag::IntArray(values) => JsonElement::Array(
            values
                .iter()
                .map(|value| number(value.to_string()))
                .collect(),
        ),
        Tag::LongArray(values) => JsonElement::Array(
            values
                .iter()
                .map(|value| number(value.to_string()))
                .collect(),
        ),
        Tag::List(items) => JsonElement::Array(items.iter().map(unwrapped).map(convert).collect()),
        Tag::Compound(compound) => JsonElement::Object(
            compound
                .iter()
                .map(|(key, value)| (key.to_owned(), convert(value)))
                .collect(),
        ),
    }
}

fn unwrapped(tag: &Tag) -> &Tag {
    match tag {
        Tag::Compound(compound) if compound.len() == 1 => compound.get("").unwrap_or(tag),
        other => other,
    }
}

fn texts(tag: &Tag, input: &JsonElement, found: &mut Vec<(usize, String)>) {
    match (tag, input) {
        (Tag::Compound(compound), JsonElement::Object(members)) => {
            found.push((node_key(input), tag.to_string()));
            found.push((members_key(members), tag.to_string()));
            for (key, value) in members {
                if let Some(child) = compound.get(key) {
                    texts(child, value, found);
                }
            }
        }
        (Tag::List(items), JsonElement::Array(values)) => {
            found.push((node_key(input), tag.to_string()));
            for (item, value) in items.iter().zip(values) {
                texts(unwrapped(item), value, found);
            }
        }
        (_, other) => found.push((node_key(other), tag.to_string())),
    }
}

pub fn decode_nbt<T>(tag: &Tag, decode: impl FnOnce(&JsonElement) -> T) -> T {
    let input = convert(tag);
    let mut found = Vec::new();
    texts(tag, &input, &mut found);
    from_nbt_texts(found, || decode(&input))
}
