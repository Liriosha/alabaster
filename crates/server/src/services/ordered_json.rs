use std::fmt;

use calcite_java::double_to_string;
use serde::Deserialize;
use serde::de::{Deserializer, Error, MapAccess, SeqAccess, Visitor};

const DETAILS: &str = "details";
const DUPLICATE: &str = "duplicate key: ";
const DUPLICATE_END: &str = "\u{0}";

pub fn duplicate_key(error: &serde_json::Error) -> Option<String> {
    let text = error.to_string();
    let (key, _) = text.strip_prefix(DUPLICATE)?.split_once(DUPLICATE_END)?;
    Some(format!("{DUPLICATE}{key}"))
}

pub enum Ordered {
    Null,
    Bool(bool),
    Number(f64),
    Text(String),
    List(Vec<Ordered>),
    Map(Vec<(String, Ordered)>),
}

impl Ordered {
    pub fn into_details(self) -> Option<Ordered> {
        match self {
            Ordered::Map(entries) => entries
                .into_iter()
                .find(|(name, _)| name == DETAILS)
                .map(|(_, value)| value),
            _ => None,
        }
    }

    pub fn java_string(&self) -> String {
        match self {
            Ordered::Null => "null".to_owned(),
            Ordered::Bool(flag) => flag.to_string(),
            Ordered::Number(number) => double_to_string(*number),
            Ordered::Text(text) => text.clone(),
            Ordered::List(values) => {
                let shown: Vec<String> = values.iter().map(Ordered::java_string).collect();
                format!("[{}]", shown.join(", "))
            }
            Ordered::Map(entries) => {
                let shown: Vec<String> = entries
                    .iter()
                    .map(|(key, value)| format!("{key}={}", value.java_string()))
                    .collect();
                format!("{{{}}}", shown.join(", "))
            }
        }
    }
}

struct OrderedVisitor;

impl<'de> Visitor<'de> for OrderedVisitor {
    type Value = Ordered;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("a JSON value")
    }

    fn visit_unit<E>(self) -> Result<Ordered, E> {
        Ok(Ordered::Null)
    }

    fn visit_bool<E>(self, flag: bool) -> Result<Ordered, E> {
        Ok(Ordered::Bool(flag))
    }

    fn visit_i64<E>(self, number: i64) -> Result<Ordered, E> {
        Ok(Ordered::Number(number as f64))
    }

    fn visit_u64<E>(self, number: u64) -> Result<Ordered, E> {
        Ok(Ordered::Number(number as f64))
    }

    fn visit_f64<E>(self, number: f64) -> Result<Ordered, E> {
        Ok(Ordered::Number(number))
    }

    fn visit_str<E>(self, text: &str) -> Result<Ordered, E> {
        Ok(Ordered::Text(text.to_owned()))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut sequence: A) -> Result<Ordered, A::Error> {
        let mut values = Vec::new();
        while let Some(value) = sequence.next_element()? {
            values.push(value);
        }
        Ok(Ordered::List(values))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Ordered, A::Error> {
        let mut entries: Vec<(String, Ordered)> = Vec::new();
        while let Some((key, value)) = map.next_entry::<String, Ordered>()? {
            if entries.iter().any(|(name, _)| *name == key) {
                return Err(A::Error::custom(format!("{DUPLICATE}{key}{DUPLICATE_END}")));
            }
            entries.push((key, value));
        }
        Ok(Ordered::Map(entries))
    }
}

impl<'de> Deserialize<'de> for Ordered {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Ordered, D::Error> {
        deserializer.deserialize_any(OrderedVisitor)
    }
}
