use std::net::SocketAddr;

use super::commands;
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

const LEAVING: &[&str] = &[
    "tp @s 0.5 -60 0.5 180 0",
    r#"summon minecraft:pig 3.5 -60 3.5 {NoAI:1b,Silent:1b,UUID:[I;9,9,9,1]}"#,
    r#"summon minecraft:armor_stand 3.5 -60 -2.5 {NoGravity:1b,Silent:1b,UUID:[I;9,9,9,2],Passengers:[{id:"minecraft:chicken",NoAI:1b,Silent:1b,UUID:[I;9,9,9,3]}]}"#,
    "execute as @e[type=!player] run data get entity @s UUID",
];

const RETURNING: &[&str] = &[
    "tp @s 0.5 -60 0.5 180 0",
    "execute as @e[type=!player] run data get entity @s UUID",
    "tick freeze",
    "kill @e[type=!player]",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "entity_reload",
        &[(OPERATOR, leave), (OPERATOR, come_back)],
    )
}

fn leave(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    commands::run(session, LEAVING);
}

fn come_back(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    commands::run(session, RETURNING);
}
