use std::fmt;

use crate::gson::push_string;

#[derive(Debug, Clone, PartialEq)]
pub enum JsonElement {
    Null,
    Bool(bool),
    Number(String),
    String(String),
    Array(Vec<JsonElement>),
    Object(Vec<(String, JsonElement)>),
}

impl JsonElement {
    pub fn get(&self, key: &str) -> Option<&JsonElement> {
        match self {
            JsonElement::Object(members) => members
                .iter()
                .find(|(name, _)| name == key)
                .map(|(_, value)| value)
                .filter(|value| **value != JsonElement::Null),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            JsonElement::String(text) => Some(text),
            _ => None,
        }
    }

    pub fn members(&self) -> Option<&[(String, JsonElement)]> {
        match self {
            JsonElement::Object(members) => Some(members),
            _ => None,
        }
    }

    pub fn elements(&self) -> Option<&[JsonElement]> {
        match self {
            JsonElement::Array(elements) => Some(elements),
            _ => None,
        }
    }

    pub fn insert(members: &mut Vec<(String, JsonElement)>, name: String, value: JsonElement) {
        match members.iter_mut().find(|(known, _)| *known == name) {
            Some((_, slot)) => *slot = value,
            None => members.push((name, value)),
        }
    }
}

impl fmt::Display for JsonElement {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut out = String::new();
        write_compact(&mut out, self);
        formatter.write_str(&out)
    }
}

fn write_compact(out: &mut String, element: &JsonElement) {
    match element {
        JsonElement::Null => out.push_str("null"),
        JsonElement::Bool(flag) => out.push_str(if *flag { "true" } else { "false" }),
        JsonElement::Number(text) => out.push_str(text),
        JsonElement::String(text) => push_string(out, text, false),
        JsonElement::Array(elements) => {
            out.push('[');
            for (index, element) in elements.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                write_compact(out, element);
            }
            out.push(']');
        }
        JsonElement::Object(members) => {
            out.push('{');
            for (index, (name, value)) in members.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                push_string(out, name, false);
                out.push(':');
                write_compact(out, value);
            }
            out.push('}');
        }
    }
}

const ABBREVIATED: usize = 10;

pub fn gson_type(element: &JsonElement) -> String {
    let shown = abbreviate_middle(&element.to_string());
    match element {
        JsonElement::Null => "null (json)".to_owned(),
        JsonElement::Array(_) => format!("an array ({shown})"),
        JsonElement::Object(_) => format!("an object ({shown})"),
        JsonElement::Number(_) => format!("a number ({shown})"),
        JsonElement::Bool(_) => format!("a boolean ({shown})"),
        JsonElement::String(_) => shown,
    }
}

fn abbreviate_middle(text: &str) -> String {
    let units: Vec<u16> = text.encode_utf16().collect();
    if units.len() <= ABBREVIATED {
        return text.to_owned();
    }
    let kept = ABBREVIATED - 3;
    let start = kept / 2 + kept % 2;
    let end = units.len() - kept / 2;
    format!(
        "{}...{}",
        String::from_utf16_lossy(&units[..start]),
        String::from_utf16_lossy(&units[end..])
    )
}
