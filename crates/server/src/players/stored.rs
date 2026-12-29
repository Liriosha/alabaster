use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use calcite_java::JavaHashMap;
use calcite_java::gson::{self, Json, Style};
use calcite_java::json::{JsonElement, parse_lenient};
use serde_json::{Map, Number, Value};

use crate::log;

const PRETTY: Style = Style {
    pretty: true,
    html_safe: true,
};

pub enum LoadError {
    Io(io::Error),
    Invalid(String),
}

impl LoadError {
    pub fn describe(&self) -> String {
        match self {
            LoadError::Io(error) => error.to_string(),
            LoadError::Invalid(message) => message.clone(),
        }
    }
}

pub trait Entry {
    fn to_json(&self, key: &str) -> Json;
}

pub struct StoredList<T> {
    path: PathBuf,
    map: JavaHashMap<String, T>,
}

impl<T> StoredList<T> {
    pub(super) fn new(path: &Path) -> StoredList<T> {
        StoredList {
            path: path.to_owned(),
            map: JavaHashMap::default(),
        }
    }

    pub fn get(&self, key: &str) -> Option<&T> {
        self.map.get(key)
    }

    pub fn contains(&self, key: &str) -> bool {
        self.map.get(key).is_some()
    }

    pub fn entries(&self) -> Vec<(&str, &T)> {
        self.map
            .iter()
            .map(|(key, value)| (key.as_str(), value))
            .collect()
    }

    pub fn remove_expired(&mut self, expired: impl Fn(&T) -> bool) {
        let keys: Vec<String> = self
            .map
            .iter()
            .filter(|(_, value)| expired(value))
            .map(|(key, _)| key.clone())
            .collect();
        for key in keys {
            self.map.remove(&key);
        }
    }
}

impl<T: Entry> StoredList<T> {
    pub fn save(&self) -> io::Result<()> {
        let objects = self
            .entries()
            .into_iter()
            .map(|(key, value)| value.to_json(key))
            .collect();
        fs::write(&self.path, gson::to_string(&Json::Array(objects), PRETTY))
    }

    pub fn add(&mut self, key: String, value: T) {
        self.map.insert(key, value);
        self.save_after("adding");
    }

    pub fn remove(&mut self, key: &str) -> bool {
        if self.map.remove(key).is_none() {
            return false;
        }
        self.save_after("removing");
        true
    }

    pub fn clear(&mut self) {
        self.map.clear();
        self.save_after("removing");
    }

    fn save_after(&self, change: &str) {
        if let Err(error) = self.save() {
            log::warn(&format!(
                "Could not save the list after {change} a user.
{error}"
            ));
        }
    }
}

pub fn read_array(path: &Path) -> Result<Option<Vec<Value>>, LoadError> {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(LoadError::Io(error)),
    };
    let text = String::from_utf8_lossy(&bytes);
    match parse_lenient(&text) {
        Ok(JsonElement::Null) => Ok(Some(Vec::new())),
        Ok(JsonElement::Array(elements)) => Ok(Some(elements.into_iter().map(to_value).collect())),
        Ok(other) => Err(LoadError::Invalid(format!(
            "com.google.gson.JsonSyntaxException: Expected a com.google.gson.JsonArray but was {}; at path $",
            gson_class(&to_value(other))
        ))),
        Err(error) => Err(LoadError::Invalid(format!(
            "{}\nCaused by: {}",
            error.syntax_exception(),
            error.cause()
        ))),
    }
}

fn to_value(element: JsonElement) -> Value {
    match element {
        JsonElement::Null => Value::Null,
        JsonElement::Bool(value) => Value::Bool(value),
        JsonElement::Number(literal) => number(&literal).unwrap_or(Value::String(literal)),
        JsonElement::String(text) => Value::String(text),
        JsonElement::Array(elements) => Value::Array(elements.into_iter().map(to_value).collect()),
        JsonElement::Object(members) => Value::Object(
            members
                .into_iter()
                .map(|(name, value)| (name, to_value(value)))
                .collect(),
        ),
    }
}

fn number(literal: &str) -> Option<Value> {
    if let Ok(whole) = literal.parse::<i64>() {
        return Some(Value::Number(Number::from(whole)));
    }
    let real = literal
        .parse::<f64>()
        .ok()
        .filter(|real| real.is_finite())?;
    Number::from_f64(real).map(Value::Number)
}

pub fn load<T>(
    path: &Path,
    parse: impl Fn(&Map<String, Value>) -> Result<Option<(String, T)>, String>,
) -> (StoredList<T>, Option<LoadError>) {
    let mut list = StoredList::new(path);
    let error = reload(&mut list, parse);
    (list, error)
}

pub fn reload<T>(
    list: &mut StoredList<T>,
    parse: impl Fn(&Map<String, Value>) -> Result<Option<(String, T)>, String>,
) -> Option<LoadError> {
    let elements = match read_array(&list.path) {
        Ok(None) => return None,
        Ok(Some(elements)) => elements,
        Err(LoadError::Io(error)) => return Some(LoadError::Io(error)),
        Err(error) => {
            list.map.clear();
            return Some(error);
        }
    };
    list.map.clear();
    for element in elements {
        let Value::Object(object) = element else {
            let message = format!(
                "com.google.gson.JsonSyntaxException: Expected entry to be a JsonObject, was {}",
                gson_kind(&element)
            );
            return Some(LoadError::Invalid(message));
        };
        match parse(&object) {
            Ok(Some((key, value))) => {
                list.map.insert(key, value);
            }
            Ok(None) => {}
            Err(message) => return Some(LoadError::Invalid(message)),
        }
    }
    None
}

pub fn text(object: &Map<String, Value>, key: &str) -> Result<Option<String>, String> {
    object.get(key).map(as_string).transpose()
}

pub fn as_string(value: &Value) -> Result<String, String> {
    match value {
        Value::String(text) => Ok(text.clone()),
        Value::Number(number) => Ok(number.to_string()),
        Value::Bool(flag) => Ok(flag.to_string()),
        Value::Array(elements) if elements.len() == 1 => as_string(&elements[0]),
        Value::Array(elements) => Err(format!(
            "java.lang.IllegalStateException: Array must have size 1, but has size {}",
            elements.len()
        )),
        Value::Null | Value::Object(_) => Err(format!(
            "java.lang.UnsupportedOperationException: {}",
            gson_class(value).trim_start_matches("com.google.gson.")
        )),
    }
}

fn gson_class(value: &Value) -> &'static str {
    match value {
        Value::Null => "com.google.gson.JsonNull",
        Value::Object(_) => "com.google.gson.JsonObject",
        Value::Array(_) => "com.google.gson.JsonArray",
        _ => "com.google.gson.JsonPrimitive",
    }
}

fn gson_kind(value: &Value) -> String {
    match value {
        Value::Null => "null".to_owned(),
        Value::Bool(_) => format!("a boolean ({value})"),
        Value::Number(_) => format!("a number ({value})"),
        Value::String(text) => format!("a string ({text})"),
        Value::Array(_) => format!("an array ({value})"),
        Value::Object(_) => format!("an object ({value})"),
    }
}
