use std::net::SocketAddr;
use std::time::Duration;

use super::commands;
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scattered_scenarios;

const DYING: Duration = Duration::from_millis(2500);

const SETUP: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule mob_drops false",
    "tp @s 0.5 -60 8.5 180 0",
    "summon minecraft:cow 0.5 -60 0.5 {NoAI:1b}",
    "summon minecraft:pig 2.5 -60 0.5 {NoAI:1b}",
    "summon minecraft:cow 4.5 -60 0.5 {NoAI:1b}",
    "summon minecraft:cow 6.5 -60 0.5 {NoAI:1b}",
    "summon minecraft:pig 8.5 -60 0.5 {NoAI:1b}",
    "summon minecraft:cow 10.5 -60 0.5 {NoAI:1b}",
];

const FROZEN: &[&str] = &[
    "summon minecraft:cow 0.5 -60 2.5 {NoAI:1b}",
    "summon minecraft:pig 2.5 -60 2.5 {NoAI:1b}",
    "summon minecraft:cow 4.5 -60 2.5 {NoAI:1b}",
    "summon minecraft:pig 6.5 -60 2.5 {NoAI:1b}",
    "tick freeze",
    "tick unfreeze",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scattered_scenarios(
        (vanilla, None),
        (ours, None),
        "dying-order",
        &[(OPERATOR, dying)],
    )
}

fn dying(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    commands::run(session, SETUP);
    session.step(
        "/kill @e[type=cow]",
        &[calcite_protocol::play::chat_command("kill @e[type=cow]")],
        DYING,
    );
    session.step(
        "/kill @e[type=pig]",
        &[calcite_protocol::play::chat_command("kill @e[type=pig]")],
        DYING,
    );
    commands::run(session, FROZEN);
    session.step(
        "/kill @e[type=!player]",
        &[calcite_protocol::play::chat_command(
            "kill @e[type=!player]",
        )],
        DYING,
    );
}
