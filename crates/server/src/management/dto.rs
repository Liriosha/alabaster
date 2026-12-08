use calcite_data::{PROTOCOL_VERSION, VERSION_NAME};
use calcite_java::json::JsonElement;
use calcite_java::uuid::uuid_to_string;

use super::discover::{object, text};

pub struct Ban<'a> {
    pub reason: Option<&'a str>,
    pub source: &'a str,
    pub expires: Option<calcite_java::date::JavaInstant>,
}

pub fn player(id: u128, name: &str) -> JsonElement {
    object(vec![
        ("id", text(&uuid_to_string(id))),
        ("name", text(name)),
    ])
}

pub fn players(list: &[(u128, &str)]) -> JsonElement {
    JsonElement::Array(list.iter().map(|(id, name)| player(*id, name)).collect())
}

pub fn integer(value: i32) -> JsonElement {
    JsonElement::Number(value.to_string())
}

pub fn server_state(started: bool, online: &[(u128, &str)]) -> JsonElement {
    let mut members = vec![("started", JsonElement::Bool(started))];
    if !online.is_empty() {
        members.push(("players", players(online)));
    }
    members.push((
        "version",
        object(vec![
            ("name", text(VERSION_NAME)),
            ("protocol", integer(PROTOCOL_VERSION)),
        ]),
    ));
    object(members)
}

pub fn operator(id: u128, name: &str, level: u8, bypasses: bool) -> JsonElement {
    object(vec![
        ("player", player(id, name)),
        ("permissionLevel", integer(i32::from(level))),
        ("bypassesPlayerLimit", JsonElement::Bool(bypasses)),
    ])
}

pub fn user_ban(id: u128, name: &str, ban: &Ban) -> JsonElement {
    let mut members = vec![("player", player(id, name))];
    members.extend(ban_fields(ban));
    object(members)
}

pub fn ip_ban(ip: &str, ban: &Ban) -> JsonElement {
    let mut members = vec![("ip", text(ip))];
    members.extend(ban_fields(ban));
    object(members)
}

fn ban_fields(ban: &Ban) -> Vec<(&'static str, JsonElement)> {
    let mut members = Vec::new();
    if let Some(reason) = ban.reason {
        members.push(("reason", text(reason)));
    }
    members.push(("source", text(ban.source)));
    if let Some(expires) = ban.expires {
        members.push(("expires", text(&expires.iso())));
    }
    members
}

pub fn game_rule(key: &str, value: calcite_world::RuleValue) -> JsonElement {
    let (kind, value) = match value {
        calcite_world::RuleValue::Bool(flag) => ("boolean", JsonElement::Bool(flag)),
        calcite_world::RuleValue::Int(number) => ("integer", integer(number)),
    };
    object(vec![
        ("type", text(kind)),
        ("value", value),
        ("key", text(key)),
    ])
}
