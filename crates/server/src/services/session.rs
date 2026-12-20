use std::net::IpAddr;

use calcite_java::uuid::{checked_uuid, uuid_to_string};
use calcite_java::{hash_map_order, string_hash, url_encode};
use calcite_protocol::{Property, group_by_name};
use serde_json::Value;

use super::Services;
use super::discovery::Service;
use crate::log;
use crate::messages::Profile;

const VERIFY: &str = "verify";
const PROFILE_BY_ID: &str = "getProfileById";
const PROFILE_ID: &str = "{profileId}";
const UNDASHED_GROUPS: [usize; 5] = [8, 4, 4, 4, 12];
const UNDASHED_UUID: usize = 32;

pub enum JoinFailure {
    Unavailable,
    Uncaught(String),
}

impl Services {
    pub fn has_joined(
        &self,
        name: &str,
        server_id: &str,
        ip: Option<IpAddr>,
    ) -> Result<Option<Profile>, JoinFailure> {
        let mut arguments = vec![
            ("username", name.to_owned()),
            ("serverId", server_id.to_owned()),
        ];
        if let Some(ip) = ip {
            arguments.push(("ip", log::host_address(ip)));
        }
        let fetched = self
            .url(Service::Session, VERIFY)
            .and_then(|url| self.http.get(&with_query(&url, &arguments)));
        match fetched {
            Ok(Some(body)) => joined_profile(&body, name).map_err(JoinFailure::Uncaught),
            Ok(None) => Ok(None),
            Err(failure) if failure.unavailable() => Err(JoinFailure::Unavailable),
            Err(_) => Ok(None),
        }
    }
}

impl Services {
    pub fn fetch_profile(&self, id: u128) -> Option<Profile> {
        let fetched = self
            .url(Service::Session, PROFILE_BY_ID)
            .map(|url| {
                with_query(
                    &url.replace(PROFILE_ID, &format!("{id:032x}")),
                    &[("unsigned", "false".to_owned())],
                )
            })
            .and_then(|url| self.http.get(&url));
        match fetched {
            Ok(Some(body)) => fetched_profile(&body),
            Ok(None) => None,
            Err(failure) => {
                log::warn_from(
                    &super::current_thread(),
                    &format!(
                        "Couldn't look up profile properties for {}
{}",
                        uuid_to_string(id),
                        failure.exception()
                    ),
                );
                None
            }
        }
    }
}

fn fetched_profile(body: &str) -> Option<Profile> {
    let Value::Object(response) = serde_json::from_str(body).ok()? else {
        return None;
    };
    let name = java_string(response.get("name")?)?;
    joined_profile(body, &name).ok().flatten()
}

fn with_query(url: &str, arguments: &[(&str, String)]) -> String {
    let hashes: Vec<i32> = arguments.iter().map(|(key, _)| string_hash(key)).collect();
    let query: Vec<String> = hash_map_order(&hashes)
        .into_iter()
        .map(|index| {
            let (key, value) = &arguments[index];
            format!("{}={}", url_encode(key), url_encode(value))
        })
        .collect();
    let joiner = match url.split_once('?') {
        Some((_, existing)) if !existing.is_empty() => '&',
        _ => '?',
    };
    format!("{url}{joiner}{}", query.join("&"))
}

fn joined_profile(body: &str, name: &str) -> Result<Option<Profile>, String> {
    let Ok(Value::Object(response)) = serde_json::from_str(body) else {
        return Ok(None);
    };
    let id = match response.get("id") {
        Some(Value::String(id)) => id.clone(),
        Some(Value::Number(id)) => id.to_string(),
        _ => return Ok(None),
    };
    let id = checked_uuid(&dashed(&id)).map_err(|error| error.exception())?;
    let properties = match response.get("properties") {
        None | Some(Value::Null) => Vec::new(),
        Some(map) => match property_map(map) {
            Some(properties) => properties,
            None => return Ok(None),
        },
    };
    Ok(Some(Profile {
        id,
        name: name.to_owned(),
        properties: group_by_name(properties),
    }))
}

pub(super) fn lenient_uuid(text: &str) -> Option<u128> {
    checked_uuid(&dashed(text)).ok()
}

fn dashed(text: &str) -> String {
    let characters: Vec<char> = text.chars().collect();
    let word = |c: &char| c.is_ascii_alphanumeric() || *c == '_';
    let Some(start) = (0..characters.len().saturating_sub(UNDASHED_UUID - 1))
        .find(|&start| characters[start..start + UNDASHED_UUID].iter().all(word))
    else {
        return text.to_owned();
    };
    let mut out: String = characters[..start].iter().collect();
    let mut at = start;
    for (index, length) in UNDASHED_GROUPS.into_iter().enumerate() {
        if index > 0 {
            out.push('-');
        }
        out.extend(&characters[at..at + length]);
        at += length;
    }
    out.extend(&characters[at..]);
    out
}

fn property_map(map: &Value) -> Option<Vec<Property>> {
    let mut properties = Vec::new();
    match map {
        Value::Object(entries) => {
            for (name, values) in entries {
                if let Value::Array(values) = values {
                    for value in values {
                        properties.push(Property {
                            name: name.clone(),
                            value: java_string(value)?,
                            signature: None,
                        });
                    }
                }
            }
        }
        Value::Array(entries) => {
            for entry in entries {
                if let Value::Object(entry) = entry {
                    let signature = match entry.get("signature") {
                        None => None,
                        Some(signature) => Some(java_string(signature)?),
                    };
                    properties.push(Property {
                        name: java_string(entry.get("name")?)?,
                        value: java_string(entry.get("value")?)?,
                        signature,
                    });
                }
            }
        }
        _ => {}
    }
    Some(properties)
}

fn java_string(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        Value::Bool(flag) => Some(flag.to_string()),
        _ => None,
    }
}
