use std::path::Path;

use calcite_java::json::{JsonElement, gson_type, parse_value_strict};

use crate::log;

const LEGACY: i32 = 0;
const PLAYER_SAFETY: i32 = 1;
const UNSUPPORTED: &str = "Could not create text filter - unsupported text filtering version used";
const CERTIFICATE_FAILED: &str = "Failed to open certificate file";
const DEFAULT_RULE: i32 = 1;
const DEFAULT_ROOM: &str = "Java:Chat";
const NEVER_DROP: i32 = -1;
const DEFAULT_REQUESTS: i32 = 7;
const CHAT_ENDPOINT: &str = "v1/chat";
const JOIN_ENDPOINT: &str = "v1/join";
const LEAVE_ENDPOINT: &str = "v1/leave";
const SCHEMES: [&str; 2] = ["http", "https"];

pub struct Legacy {
    pub chat_url: String,
    pub join_url: String,
    pub leave_url: String,
    pub legacy_chat: bool,
    pub rule_id: i32,
    pub server_id: String,
    pub room_id: String,
    pub hashes_to_drop: i32,
    pub max_concurrent_requests: usize,
    pub api_key: String,
}
const SAFETY_READS: [(&str, Read); 13] = [
    ("apiServer", Read::Text),
    ("apiPath", Read::Text),
    ("scope", Read::Text),
    ("serverId", Read::OptionalText),
    ("applicationId", Read::Text),
    ("tenantId", Read::Text),
    ("roomId", Read::OptionalText),
    ("certificatePath", Read::Text),
    ("certificatePassword", Read::OptionalText),
    ("hashesToDrop", Read::OptionalInt),
    ("maxConcurrentRequests", Read::OptionalInt),
    ("fullyFilteredEvents", Read::TextArray),
    ("connectionReadTimeoutMs", Read::OptionalInt),
];

#[derive(Clone, Copy)]
enum Read {
    Text,
    OptionalText,
    OptionalInt,
    TextArray,
}

pub fn read(config: &str, version: i32, thread: &str) -> Result<Option<Legacy>, String> {
    if config.trim().is_empty() {
        return Ok(None);
    }
    match version {
        LEGACY => match legacy(config) {
            Ok(settings) => return Ok(Some(settings)),
            Err(exception) => log::warn_from(
                thread,
                &format!("Failed to parse chat filter config {config}\n{exception}"),
            ),
        },
        PLAYER_SAFETY => {
            let members = object(config)?;
            for (name, read) in SAFETY_READS {
                read_field(&members, name, read)?;
            }
            if !string(&members, "certificatePath").is_ok_and(|path| Path::new(&path).is_file()) {
                log::warn_from(thread, CERTIFICATE_FAILED);
            }
        }
        _ => log::warn_from(thread, UNSUPPORTED),
    }
    Ok(None)
}

fn read_field(members: &[(String, JsonElement)], name: &str, read: Read) -> Result<(), String> {
    match (read, member(members, name)) {
        (Read::Text, _) => string(members, name).map(drop),
        (Read::OptionalText | Read::OptionalInt, None) => Ok(()),
        (Read::OptionalText, Some(_)) => string(members, name).map(drop),
        (Read::OptionalInt, Some(value)) => int(name, value),
        (Read::TextArray, None) => Err(format!("com.google.gson.JsonSyntaxException: Missing {name}, expected to find a JsonArray")),
        (Read::TextArray, Some(JsonElement::Array(elements))) => elements.iter().try_for_each(|element| match element {
            JsonElement::String(_) | JsonElement::Number(_) | JsonElement::Bool(_) => Ok(()),
            other => Err(format!("com.google.gson.JsonSyntaxException: Expected filteredEvent to be a string, was {}", gson_type(other))),
        }),
        (Read::TextArray, Some(other)) => Err(format!("com.google.gson.JsonSyntaxException: Expected {name} to be a JsonArray, was {}", gson_type(other))),
    }
}

fn int(name: &str, value: &JsonElement) -> Result<(), String> {
    match value {
        JsonElement::Number(_) => Ok(()),
        other => Err(format!(
            "com.google.gson.JsonSyntaxException: Expected {name} to be a Int, was {}",
            gson_type(other)
        )),
    }
}

fn object(config: &str) -> Result<Vec<(String, JsonElement)>, String> {
    match parse_value_strict(config) {
        Ok(JsonElement::Object(members)) => Ok(members),
        Ok(JsonElement::Array(_)) => Err(not_object("JsonArray")),
        Ok(JsonElement::Null) => Err(not_object("JsonNull")),
        Ok(_) => Err(not_object("JsonPrimitive")),
        Err(error) => Err(format!(
            "com.google.gson.JsonParseException: {}\nCaused by: {}",
            error.cause(),
            error.cause()
        )),
    }
}

fn not_object(kind: &str) -> String {
    format!(
        "com.google.gson.JsonSyntaxException: Expected a com.google.gson.JsonObject but was com.google.gson.{kind}; at path $"
    )
}

pub fn member<'a>(members: &'a [(String, JsonElement)], name: &str) -> Option<&'a JsonElement> {
    members
        .iter()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value)
}

fn string(members: &[(String, JsonElement)], name: &str) -> Result<String, String> {
    match member(members, name) {
        None => Err(format!(
            "com.google.gson.JsonSyntaxException: Missing {name}, expected to find a string"
        )),
        Some(JsonElement::String(text) | JsonElement::Number(text)) => Ok(text.clone()),
        Some(JsonElement::Bool(flag)) => Ok(flag.to_string()),
        Some(other) => Err(format!(
            "com.google.gson.JsonSyntaxException: Expected {name} to be a string, was {}",
            gson_type(other)
        )),
    }
}

fn optional_string(
    members: &[(String, JsonElement)],
    name: &str,
    default: &str,
) -> Result<String, String> {
    match member(members, name) {
        None => Ok(default.to_owned()),
        Some(_) => string(members, name),
    }
}

fn optional_int(
    members: &[(String, JsonElement)],
    name: &str,
    default: i32,
) -> Result<i32, String> {
    match member(members, name) {
        None => Ok(default),
        Some(value) => int(name, value).map(|()| java_int(value)),
    }
}

pub fn java_int(value: &JsonElement) -> i32 {
    let JsonElement::Number(text) = value else {
        return 0;
    };
    text.parse::<i32>()
        .or_else(|_| text.parse::<i64>().map(|long| long as i32))
        .unwrap_or_else(|_| text.parse::<f64>().map_or(0, |double| double as i64 as i32))
}

fn host(server: &str) -> Result<String, String> {
    let Some((scheme, rest)) = server.split_once("://") else {
        return Err("java.lang.IllegalArgumentException: URI is not absolute".to_owned());
    };
    if !SCHEMES.contains(&scheme.to_ascii_lowercase().as_str()) {
        return Err(format!(
            "java.net.MalformedURLException: unknown protocol: {}",
            scheme.to_ascii_lowercase()
        ));
    }
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    Ok(format!("{scheme}://{authority}"))
}

fn legacy(config: &str) -> Result<Legacy, String> {
    let members = object(config)?;
    let host = host(&string(&members, "apiServer")?)?;
    let api_key = string(&members, "apiKey")?;
    if api_key.is_empty() {
        return Err("java.lang.IllegalArgumentException: Missing API key".to_owned());
    }
    let rule_id = optional_int(&members, "ruleId", DEFAULT_RULE)?;
    let server_id = optional_string(&members, "serverId", "")?;
    let room_id = optional_string(&members, "roomId", DEFAULT_ROOM)?;
    let hashes_to_drop = optional_int(&members, "hashesToDrop", NEVER_DROP)?;
    let max_concurrent_requests =
        optional_int(&members, "maxConcurrentRequests", DEFAULT_REQUESTS)?;
    let endpoints = match member(&members, "endpoints") {
        None => Vec::new(),
        Some(JsonElement::Object(endpoints)) => endpoints.clone(),
        Some(other) => {
            return Err(format!(
                "com.google.gson.JsonSyntaxException: Expected endpoints to be a JsonObject, was {}",
                gson_type(other)
            ));
        }
    };
    let chat = optional_string(&endpoints, "chat", CHAT_ENDPOINT)?;
    let join = optional_string(&endpoints, "join", JOIN_ENDPOINT)?;
    let leave = optional_string(&endpoints, "leave", LEAVE_ENDPOINT)?;
    let max_concurrent_requests = usize::try_from(max_concurrent_requests)
        .ok()
        .filter(|&requests| requests > 0)
        .ok_or_else(|| "java.lang.IllegalArgumentException".to_owned())?;
    Ok(Legacy {
        chat_url: format!("{host}/{chat}"),
        join_url: format!("{host}/{join}"),
        leave_url: format!("{host}/{leave}"),
        legacy_chat: chat == CHAT_ENDPOINT,
        rule_id,
        server_id,
        room_id,
        hashes_to_drop,
        max_concurrent_requests,
        api_key,
    })
}
