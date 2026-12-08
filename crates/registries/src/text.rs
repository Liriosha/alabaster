use std::sync::OnceLock;

use calcite_codec::DataResult;
use calcite_java::json::JsonElement;
use calcite_nbt::{Compound, Tag};

use crate::decode::{Named, TextDecoder};

const CONTENT_KEYS: [&str; 7] = [
    "text",
    "translate",
    "keybind",
    "selector",
    "nbt",
    "sprite",
    "player",
];

static INSTALLED: OnceLock<TextDecoder> = OnceLock::new();

pub fn install(decoder: TextDecoder) {
    let _ = INSTALLED.set(decoder);
}

pub fn installed() -> TextDecoder {
    INSTALLED.get().copied().unwrap_or(plain)
}

pub fn plain<'a>(input: &'a JsonElement, _: &mut Named) -> DataResult<'a, Tag> {
    if valid(input) {
        DataResult::Success(canonical(input))
    } else {
        DataResult::error(move || format!("Not a text component: {input}"))
    }
}

fn valid(input: &JsonElement) -> bool {
    match input {
        JsonElement::String(_) => true,
        JsonElement::Array(items) => !items.is_empty() && items.iter().all(valid),
        JsonElement::Object(members) => {
            let has_content = members
                .iter()
                .any(|(key, _)| CONTENT_KEYS.contains(&key.as_str()) || key == "score");
            has_content && input.get("extra").is_none_or(|extra| matches!(extra, JsonElement::Array(items) if !items.is_empty() && items.iter().all(valid)))
        }
        _ => false,
    }
}

fn canonical(input: &JsonElement) -> Tag {
    match input {
        JsonElement::Array(items) => {
            let mut first = expanded(canonical(&items[0]));
            let mut extra = match first.remove("extra") {
                Some(Tag::List(extra)) => extra,
                _ => Vec::new(),
            };
            extra.extend(items[1..].iter().map(canonical));
            first.insert("extra".to_owned(), Tag::List(extra));
            Tag::Compound(first)
        }
        JsonElement::Object(members) => {
            let mut compound = Compound::new();
            for (key, value) in members {
                let converted = if key == "extra" {
                    extra(value)
                } else {
                    converted(value)
                };
                compound.insert(key.clone(), converted);
            }
            collapsed(compound)
        }
        other => converted(other),
    }
}

fn extra(value: &JsonElement) -> Tag {
    match value {
        JsonElement::Array(items) => Tag::List(items.iter().map(canonical).collect()),
        other => converted(other),
    }
}

fn expanded(tag: Tag) -> Compound {
    match tag {
        Tag::Compound(compound) => compound,
        Tag::String(text) => {
            let mut compound = Compound::new();
            compound.insert("text".to_owned(), Tag::String(text));
            compound
        }
        _ => Compound::new(),
    }
}

fn collapsed(compound: Compound) -> Tag {
    match (compound.len(), compound.get("text")) {
        (1, Some(Tag::String(text))) => Tag::String(text.clone()),
        _ => Tag::Compound(compound),
    }
}

pub fn converted(value: &JsonElement) -> Tag {
    match value {
        JsonElement::Null => Tag::Compound(Compound::new()),
        JsonElement::Bool(flag) => Tag::Byte(i8::from(*flag)),
        JsonElement::Number(text) => match text.parse::<i64>() {
            Ok(whole) if i32::try_from(whole).is_ok() => Tag::Int(whole as i32),
            Ok(whole) => Tag::Long(whole),
            Err(_) => Tag::Double(text.parse::<f64>().unwrap_or(0.0)),
        },
        JsonElement::String(text) => Tag::String(text.clone()),
        JsonElement::Array(items) => Tag::List(items.iter().map(converted).collect()),
        JsonElement::Object(members) => {
            let mut compound = Compound::new();
            for (key, value) in members {
                compound.insert(key.clone(), converted(value));
            }
            Tag::Compound(compound)
        }
    }
}

pub fn dynamic(value: &JsonElement) -> Tag {
    match value {
        JsonElement::Number(text) => number(text),
        JsonElement::Array(items) => Tag::List(items.iter().map(dynamic).collect()),
        JsonElement::Object(members) => Tag::Compound(
            members
                .iter()
                .map(|(key, value)| (key.clone(), dynamic(value)))
                .collect(),
        ),
        other => converted(other),
    }
}

fn number(text: &str) -> Tag {
    let value = text.parse::<f64>().unwrap_or(0.0);
    let whole = text
        .parse::<i64>()
        .ok()
        .or_else(|| (value.fract() == 0.0 && value.abs() < 9.2e18).then_some(value as i64));
    match whole {
        Some(whole) if i8::try_from(whole).is_ok() => Tag::Byte(whole as i8),
        Some(whole) if i16::try_from(whole).is_ok() => Tag::Short(whole as i16),
        Some(whole) if i32::try_from(whole).is_ok() => Tag::Int(whole as i32),
        Some(whole) => Tag::Long(whole),
        None if f64::from(value as f32) == value => Tag::Float(value as f32),
        None => Tag::Double(value),
    }
}
