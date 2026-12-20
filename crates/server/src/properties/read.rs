use std::collections::{BTreeMap, HashMap};

use calcite_java::json::{JsonElement, parse_value_strict};

use crate::config::{OutOfRange, Rule};

fn json_object(raw: &str) -> Result<String, String> {
    let kind = match parse_value_strict(raw) {
        Ok(object @ JsonElement::Object(_)) => return Ok(object.to_string()),
        Ok(JsonElement::Array(_)) => "JsonArray",
        Ok(JsonElement::Null) => "JsonNull",
        Ok(_) => "JsonPrimitive",
        Err(error) => {
            let cause = error.cause();
            return Err(format!(
                "com.google.gson.JsonParseException: {cause}\nCaused by: {cause}"
            ));
        }
    };
    Err(format!(
        "com.google.gson.JsonSyntaxException: Expected a com.google.gson.JsonObject but was com.google.gson.{kind}; at path $"
    ))
}

pub(super) fn normalize(raw: Option<&str>, rule: &Rule) -> Result<Option<String>, String> {
    let value = match rule {
        Rule::Bool { default } => raw
            .map_or(*default, |raw| raw.eq_ignore_ascii_case("true"))
            .to_string(),
        Rule::Int { default } => raw
            .and_then(|raw| raw.parse::<i32>().ok())
            .unwrap_or(*default)
            .to_string(),
        Rule::Long { default } => raw
            .and_then(|raw| raw.parse::<i64>().ok())
            .unwrap_or(*default)
            .to_string(),
        Rule::Text { default } => raw.map_or_else(|| default.clone(), str::to_owned),
        Rule::Json { default } => match raw {
            Some("") | None => default.clone(),
            Some(raw) => json_object(raw)?,
        },
        Rule::Lowercase { default } => raw.map_or_else(|| default.clone(), str::to_lowercase),
        Rule::Clamped {
            min,
            max,
            strict,
            default,
        } => match raw.map(str::parse::<i32>) {
            None => *default,
            Some(Ok(number)) => number.clamp(*min, *max),
            Some(Err(_)) if *strict => {
                return Err(format!(
                    "java.lang.NumberFormatException: For input string: \"{}\"",
                    raw.unwrap_or_default()
                ));
            }
            Some(Err(_)) => *default,
        }
        .to_string(),
        Rule::Enum {
            names,
            out_of_range,
            default,
        } => match raw {
            None => default.clone(),
            Some(raw) => match raw.parse::<i32>() {
                Ok(number) => {
                    let count = names.len() as i32;
                    let index = match out_of_range {
                        OutOfRange::Wrap => number.rem_euclid(count),
                        OutOfRange::First if (0..count).contains(&number) => number,
                        OutOfRange::First => 0,
                    };
                    names[index as usize].clone()
                }
                Err(_) if names.iter().any(|name| name == raw) => raw.to_owned(),
                Err(_) => default.clone(),
            },
        },
        Rule::Secret { length, alphabet } => match raw {
            Some(raw) => raw.to_owned(),
            None => random_secret(*length, alphabet)?,
        },
        Rule::Removed => return Ok(None),
    };
    Ok(Some(value))
}

fn random_secret(length: usize, alphabet: &str) -> Result<String, String> {
    let symbols: Vec<char> = alphabet.chars().collect();
    let limit = 256 - 256 % symbols.len();
    let mut secret = Vec::with_capacity(length);
    let mut bytes = [0u8; 64];
    while secret.len() < length {
        getrandom::fill(&mut bytes).map_err(|error| error.to_string())?;
        let accepted = bytes.iter().filter(|&&byte| usize::from(byte) < limit);
        secret.extend(accepted.map(|&byte| symbols[usize::from(byte) % symbols.len()]));
    }
    secret.truncate(length);
    Ok(secret.into_iter().collect())
}

pub(super) struct Reader<'a> {
    pub(super) values: &'a HashMap<String, String>,
    pub(super) rules: &'a BTreeMap<String, Rule>,
}

impl Reader<'_> {
    fn value(&self, key: &str, expected: fn(&Rule) -> bool) -> Result<&str, String> {
        match self.rules.get(key) {
            Some(rule) if expected(rule) => Ok(self
                .values
                .get(key)
                .expect("normalized properties have every key")),
            Some(_) => Err(format!("property {key} has the wrong kind in server.toml")),
            None => Err(format!("property {key} is missing from server.toml")),
        }
    }

    pub(super) fn bool(&self, key: &str) -> Result<bool, String> {
        Ok(self.value(key, |rule| matches!(rule, Rule::Bool { .. }))? == "true")
    }

    pub(super) fn int(&self, key: &str) -> Result<i32, String> {
        self.value(key, |rule| matches!(rule, Rule::Int { .. }))?
            .parse()
            .map_err(|_| format!("property {key} did not normalize to an int"))
    }

    pub(super) fn long(&self, key: &str) -> Result<i64, String> {
        self.value(key, |rule| matches!(rule, Rule::Long { .. }))?
            .parse()
            .map_err(|_| format!("property {key} did not normalize to a long"))
    }

    pub(super) fn clamped(&self, key: &str) -> Result<i32, String> {
        self.value(key, |rule| matches!(rule, Rule::Clamped { .. }))?
            .parse()
            .map_err(|_| format!("property {key} did not normalize to an int"))
    }

    pub(super) fn choice(&self, key: &str) -> Result<u8, String> {
        let value = self.value(key, |rule| matches!(rule, Rule::Enum { .. }))?;
        let Some(Rule::Enum { names, .. }) = self.rules.get(key) else {
            unreachable!("value checked the kind");
        };
        names
            .iter()
            .position(|name| name == value)
            .map(|index| index as u8)
            .ok_or_else(|| format!("property {key} did not normalize to one of its names"))
    }

    pub(super) fn lowercase(&self, key: &str) -> Result<String, String> {
        Ok(self
            .value(key, |rule| matches!(rule, Rule::Lowercase { .. }))?
            .to_owned())
    }

    pub(super) fn json(&self, key: &str) -> Result<String, String> {
        Ok(self
            .value(key, |rule| matches!(rule, Rule::Json { .. }))?
            .to_owned())
    }

    pub(super) fn text(&self, key: &str) -> Result<String, String> {
        Ok(self
            .value(key, |rule| matches!(rule, Rule::Text { .. }))?
            .to_owned())
    }

    pub(super) fn secret(&self, key: &str) -> Result<String, String> {
        Ok(self
            .value(key, |rule| matches!(rule, Rule::Secret { .. }))?
            .to_owned())
    }
}
