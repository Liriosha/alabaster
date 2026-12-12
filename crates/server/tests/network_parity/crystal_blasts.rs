use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play;

use super::commands::{self, synced_command};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scattered_scenarios;

pub const GROUP: &str = "crystal-blasts";
const SETTLE: Duration = Duration::from_millis(1500);
const PERFORM_RESPAWN: i32 = 0;

const SCENE: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule mob_drops false",
    "gamerule natural_health_regeneration false",
    "difficulty normal",
    "gamemode creative",
    "forceload add 0 20",
    "setblock 0 -48 0 obsidian",
    "tp @s 0.5 -47 0.5 -90 0",
];
const PIG: &str =
    "summon pig 0.5 -60 20.5 {NoAI:1b,Silent:1b,PersistenceRequired:1b,UUID:[I;7,7,16,1]}";
const CRYSTAL: &[&str] = &[
    "summon end_crystal 3.5 -47 0.5 {ShowBottom:0b,UUID:[I;7,7,16,2]}",
    "gamemode survival",
];
const SHATTER: &str = "damage 00000007-0000-0007-0000-001000000002 1 minecraft:mob_attack by 00000007-0000-0007-0000-001000000001";
const CLEARED: &[&str] = &[
    "tp @s 0.5 -60 0.5 -90 0",
    "setblock 0 -48 0 air",
    "kill @e[type=pig]",
    "forceload remove 0 20",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scattered_scenarios(
        (vanilla, None),
        (ours, None),
        GROUP,
        &[(OPERATOR, blown_up)],
    )
}

fn blown_up(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    session.transcript.attributes_last = true;
    commands::run(session, SCENE);
    synced_command(session, PIG, SETTLE);
    commands::run(session, CRYSTAL);
    session.step(
        "has a pig shatter the crystal beside it",
        &[play::chat_command(SHATTER)],
        SETTLE,
    );
    session.defer_teleports();
    session.step(
        "respawns after the blast",
        &[play::client_command(PERFORM_RESPAWN)],
        SETTLE,
    );
    session.confirm_teleport();
    session.step("has arrived", &[], SETTLE);
    session.transcript.confirm_teleports = true;
    commands::run(session, CLEARED);
    session.step("watches the pig die", &[], SETTLE);
}
