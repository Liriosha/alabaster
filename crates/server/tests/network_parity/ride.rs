use std::net::SocketAddr;
use std::time::Duration;

use super::commands::{command_in_phase, run, suggest, synced_command};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

const RIDE_COMMANDS: &[&str] = &[
    "ride Operator dismount",
    "ride @s mount @s",
    "ride @s mount Operator",
    "ride Nobody mount @s",
    "ride @s mount Nobody",
    "ride Nobody dismount",
    "ride @a mount @s",
    "ride @s mount @e[type=item]",
    "ride @s mount @e[type=item,limit=1]",
    "ride @s",
    "ride @s fly",
    "execute as @s run ride @s dismount",
];
const PIG_RIDES: &[&str] = &[
    "summon pig 2.5 -60 0.5 {NoAI:1b,Silent:1b,UUID:[I;1,2,3,4],DeathLootTable:\"minecraft:empty\"}",
    "ride @s mount @e[type=pig,limit=1]",
    "ride @s mount @e[type=pig,limit=1]",
    "ride @s dismount",
    "ride @s mount @e[type=pig,limit=1]",
    "ride @s dismount",
    "ride @s dismount",
    "kill @e[type=pig]",
];
const MOUNTING: &[&str] = &[
    "gamerule mob_drops false",
    "tp @s 0.5 -60 4.5 180 0",
    "summon minecraft:pig 0.5 -60 0.5 {NoAI:1b,Silent:1b,Rotation:[90f,0f],UUID:[I;7,7,7,1]}",
];
const COW: &str = "summon minecraft:cow 3.5 -60 0.5 {NoAI:1b,Silent:1b,UUID:[I;7,7,7,2]}";
const STACKED: &[&str] = &[
    "ride @s mount @e[type=pig,limit=1]",
    "ride @s mount @e[type=cow,limit=1]",
    "ride @e[type=cow,limit=1] mount @e[type=pig,limit=1]",
    r#"tellraw @s {"nbt":"Passengers[].id","entity":"@e[type=pig,limit=1]"}"#,
    "ride @s dismount",
];
const COW_DISMOUNT: &str = "ride @e[type=cow,limit=1] dismount";
const UNSTACKED: &[&str] = &[
    r#"tellraw @s {"nbt":"Pos","entity":"@e[type=cow,limit=1]"}"#,
    "kill @e[type=!player]",
];
const SETTLE: Duration = Duration::from_millis(1500);
const RIDE_SUGGESTIONS: &[&str] = &["/ride ", "/ride @s ", "/ride @s mount ", "/ride @s d"];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios((vanilla, None), (ours, None), "ride", &[(OPERATOR, ride)])
}

fn ride(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    run(session, RIDE_COMMANDS);
    run(session, PIG_RIDES);
    run(session, MOUNTING);
    let summoned = synced_command(session, COW, SETTLE);
    run(session, STACKED);
    command_in_phase(session, summoned, COW_DISMOUNT, SETTLE);
    run(session, UNSTACKED);
    suggest(session, RIDE_SUGGESTIONS);
}
