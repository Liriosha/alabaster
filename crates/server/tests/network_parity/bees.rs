use std::net::SocketAddr;
use std::time::Duration;

use super::commands::{self, command_in_phase, step_ticks_in_phase, synced_command};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scattered_scenarios;

const SETTLE: Duration = Duration::from_millis(1500);
const SETUP: &[&str] = &[
    "gamerule mob_drops false",
    "give @s minecraft:dandelion",
    "tick freeze",
];
const OPEN_AIR: &str = "summon bee ~6 ~2 ~1 {Silent:1b,Rotation:[0f,0f]}";
const WALL: &str = "fill ~-4 ~-1 ~-3 ~-4 ~4 ~3 minecraft:stone";
const WALLED: &str = "summon bee ~-8 ~1 ~ {Silent:1b,Rotation:[90f,0f]}";
const BABY: &str = "summon bee ~2 ~3 ~-7 {Silent:1b,Age:-24000,Rotation:[180f,0f]}";
const FLIGHT_TICKS: u64 = 100;

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scattered_scenarios((vanilla, None), (ours, None), "bees", &[(OPERATOR, fly)])
}

fn fly(session: &mut Session) {
    commands::run(session, SETUP);
    let summoned = synced_command(session, OPEN_AIR, SETTLE);
    step_ticks_in_phase(session, summoned, FLIGHT_TICKS);
    commands::run(session, &[WALL]);
    command_in_phase(session, summoned, WALLED, SETTLE);
    step_ticks_in_phase(session, summoned, FLIGHT_TICKS);
    command_in_phase(session, summoned, BABY, SETTLE);
    step_ticks_in_phase(session, summoned, FLIGHT_TICKS);
}
