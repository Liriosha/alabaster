use std::net::SocketAddr;
use std::time::Duration;

use super::commands::{self, command_in_phase, step_ticks_in_phase, synced_command};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scattered_scenarios;

pub const GROUP: &str = "stepped-blocks";
const SETTLE: Duration = Duration::from_millis(1500);

const FIELD: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule mob_drops false",
    "tp @s 0.5 -60 0.5 0 0",
    "gamemode creative",
    "tick freeze",
    "setblock 3 -61 0 minecraft:redstone_ore",
    "setblock 6 -61 0 minecraft:redstone_ore",
    "setblock 0 -61 3 minecraft:redstone_ore",
];
const WALKER: &str = r#"summon pig 3.5 -60 0.5 {NoAI:1b,Silent:1b,OnGround:1b,Tags:["walker"]}"#;
const DROPPED: &str = r#"summon item 6.5 -60 0.5 {Item:{id:"minecraft:stick"},PickupDelay:32767}"#;
const ORE_TICKS: u64 = 4;
const LIT: &[&str] = &[
    "execute if block 3 -61 0 minecraft:redstone_ore[lit=true]",
    "execute if block 6 -61 0 minecraft:redstone_ore[lit=true]",
    "kill @e[type=item]",
];
const ONTO_ORE: &[&str] = &["tp @s 0.5 -60 3.5"];
const TROD: &[&str] = &[
    "execute if block 0 -61 3 minecraft:redstone_ore[lit=true]",
    "tp @s 0.5 -60 0.5",
];
const SENSOR: &[&str] = &["setblock 12 -60 0 minecraft:sculk_sensor"];
const STANDER: &str =
    r#"summon pig 12.5 -59.5 0.5 {NoAI:1b,Silent:1b,OnGround:1b,Tags:["stander"]}"#;
const SENSOR_TICKS: u64 = 70;
const HEARD: &[&str] = &["data get block 12 -60 0 last_vibration_frequency"];
const GONE: &[&str] = &["kill @e[type=pig]"];
const DYING_TICKS: u64 = 25;

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scattered_scenarios((vanilla, None), (ours, None), GROUP, &[(OPERATOR, trodden)])
}

fn trodden(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    session.transcript.mask_mob_heads = true;
    commands::run(session, FIELD);
    let summoned = synced_command(session, WALKER, SETTLE);
    command_in_phase(session, summoned, DROPPED, SETTLE);
    step_ticks_in_phase(session, summoned, ORE_TICKS);
    commands::run(session, LIT);
    commands::run(session, ONTO_ORE);
    step_ticks_in_phase(session, summoned, ORE_TICKS);
    commands::run(session, TROD);
    commands::run(session, SENSOR);
    command_in_phase(session, summoned, STANDER, SETTLE);
    step_ticks_in_phase(session, summoned, SENSOR_TICKS);
    commands::run(session, HEARD);
    session.transcript.hide_system_chat = true;
    commands::run(session, GONE);
    step_ticks_in_phase(session, summoned, DYING_TICKS);
}
