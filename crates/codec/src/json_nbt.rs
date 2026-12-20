use std::cell::RefCell;
use std::collections::HashMap;

use calcite_java::json::JsonElement;
use calcite_nbt::{Compound, Tag};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Bool,
    Null,
    Other,
}

pub struct Node {
    pub kind: Kind,
    pub text: String,
}

thread_local! {
    static NODES: RefCell<Option<HashMap<usize, (Kind, String)>>> = const { RefCell::new(None) };
}

pub fn convert(value: &JsonElement) -> Tag {
    match value {
        JsonElement::Null => Tag::Compound(Compound::new()),
        JsonElement::Bool(flag) => Tag::Byte(i8::from(*flag)),
        JsonElement::Number(text) => number(text),
        JsonElement::String(text) => Tag::String(text.clone()),
        JsonElement::Array(elements) => Tag::List(elements.iter().map(convert).collect()),
        JsonElement::Object(members) => {
            let mut compound = Compound::new();
            for (key, value) in members
                .iter()
                .filter(|(_, value)| *value != JsonElement::Null)
            {
                compound.insert(key.clone(), convert(value));
            }
            Tag::Compound(compound)
        }
    }
}

fn number(text: &str) -> Tag {
    match exact_long(text) {
        Some(long) if i64::from(long as i8) == long => Tag::Byte(long as i8),
        Some(long) if i64::from(long as i16) == long => Tag::Short(long as i16),
        Some(long) if i64::from(long as i32) == long => Tag::Int(long as i32),
        Some(long) => Tag::Long(long),
        None => {
            let double = text.parse::<f64>().unwrap_or(0.0);
            if f64::from(double as f32) == double {
                Tag::Float(double as f32)
            } else {
                Tag::Double(double)
            }
        }
    }
}

fn exact_long(text: &str) -> Option<i64> {
    let (mantissa, exponent) = match text.find(['e', 'E']) {
        Some(split) => (&text[..split], text[split + 1..].parse::<i64>().ok()?),
        None => (text, 0),
    };
    let (negative, mantissa) = match mantissa.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, mantissa),
    };
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let fraction = fraction.trim_end_matches('0');
    let shift = exponent - fraction.len() as i64;
    let digits = format!("{whole}{fraction}");
    let digits = digits.trim_start_matches('0');
    let mut value: i128 = if digits.is_empty() {
        0
    } else {
        digits.parse().ok()?
    };
    if shift < 0 {
        let divisor = 10i128.checked_pow(u32::try_from(-shift).ok()?)?;
        if value % divisor != 0 {
            return None;
        }
        value /= divisor;
    } else if value != 0 {
        value = value.checked_mul(10i128.checked_pow(u32::try_from(shift).ok()?)?)?;
    }
    i64::try_from(if negative { -value } else { value }).ok()
}

pub fn decode_json<T>(input: &JsonElement, decode: impl FnOnce(&Tag) -> T) -> T {
    let tag = convert(input);
    if crate::json::reading_nbt() {
        return decode(&tag);
    }
    let mut nodes = HashMap::new();
    record(input, &tag, &mut nodes);
    let outer = NODES.replace(Some(nodes));
    let decoded = decode(&tag);
    NODES.set(outer);
    decoded
}

fn record(value: &JsonElement, tag: &Tag, nodes: &mut HashMap<usize, (Kind, String)>) {
    let kind = match value {
        JsonElement::Bool(_) => Kind::Bool,
        JsonElement::Null => Kind::Null,
        _ => Kind::Other,
    };
    nodes.insert(address(tag), (kind, value.to_string()));
    match (value, tag) {
        (JsonElement::Array(elements), Tag::List(tags)) => {
            elements
                .iter()
                .zip(tags)
                .for_each(|(element, tag)| record(element, tag, nodes));
        }
        (JsonElement::Object(members), Tag::Compound(compound)) => {
            nodes.insert(
                compound as *const Compound as usize,
                (kind, value.to_string()),
            );
            for (key, member) in members {
                if let Some(tag) = compound.get(key) {
                    record(member, tag, nodes);
                }
            }
        }
        _ => {}
    }
}

fn address(tag: &Tag) -> usize {
    tag as *const Tag as usize
}

pub fn active() -> bool {
    NODES.with_borrow(Option::is_some)
}

pub fn node(tag: &Tag) -> Option<Node> {
    NODES.with_borrow(|nodes| {
        let nodes = nodes.as_ref()?;
        Some(match nodes.get(&address(tag)) {
            Some((kind, text)) => Node {
                kind: *kind,
                text: text.clone(),
            },
            None => Node {
                kind: Kind::Other,
                text: tag.to_string(),
            },
        })
    })
}

pub fn shown_compound(compound: &Compound) -> String {
    let known = NODES.with_borrow(|nodes| {
        nodes
            .as_ref()?
            .get(&(compound as *const Compound as usize))
            .map(|(_, text)| text.clone())
    });
    known.unwrap_or_else(|| Tag::Compound(compound.clone()).to_string())
}

pub fn shown(tag: &Tag) -> String {
    node(tag).map_or_else(|| tag.to_string(), |node| node.text)
}

pub fn entries(compound: &Compound) -> Vec<(&str, &Tag)> {
    if active() {
        compound.iter().collect()
    } else {
        compound.iter_java_order().collect()
    }
}

pub fn missed(failed: &[(&str, &Tag)]) -> String {
    if !active() {
        let mut compound = Compound::new();
        for (key, value) in failed {
            compound.insert((*key).to_owned(), (*value).clone());
        }
        return Tag::Compound(compound).to_string();
    }
    let members: Vec<String> = failed
        .iter()
        .map(|(key, value)| {
            format!(
                "{}:{}",
                JsonElement::String((*key).to_owned()),
                shown(value)
            )
        })
        .collect();
    format!("{{{}}}", members.join(","))
}
