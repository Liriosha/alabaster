use std::net::SocketAddr;
use std::time::Duration;

use super::commands::{self, step_ticks_in_phase, synced_command};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scattered_scenarios;

const SETTLE: Duration = Duration::from_millis(1500);
const ROOST: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule mob_drops false",
    "gamemode creative",
    "tp @s 20.5 -60 0.5 -90 0",
    "tick freeze",
    "fill 24 -57 -3 28 -57 3 minecraft:stone",
];
const HANGING: &str =
    "summon bat 24.5 -58.3 -1.5 {NoAI:1b,BatFlags:1b,Rotation:[0f,0f],Tags:[\"hanging\"]}";
const ROOSTERS: &[&str] = &[
    "summon bat 26.5 -58.6 0.5 {NoAI:1b,BatFlags:0b,Rotation:[0f,0f],Tags:[\"awake\"]}",
    "summon bat 28.5 -59 2.5 {NoAI:1b,Rotation:[90f,0f],Tags:[\"fresh\"]}",
];
const SETTLE_TICKS: u64 = 2;
const HURTS: &[&str] = &[
    "damage @e[tag=hanging,limit=1] 1 minecraft:generic by @s",
    "damage @e[tag=awake,limit=1] 1 minecraft:generic",
    "execute if entity @e[tag=hanging,nbt={BatFlags:0b}]",
    "execute if entity @e[tag=fresh,nbt={BatFlags:0b,Pos:[28.5d,-59.0d,2.5d]}]",
];
const FALL_TICKS: u64 = 10;
const KILLS: &[&str] = &["kill @e[tag=awake,limit=1]"];
const DYING_TICKS: u64 = 25;
const CLEAR: &[&str] = &["kill @e[type=!player]"];
const RESAVE: &[&str] = &[
    "setblock 24 -64 -8 minecraft:obsidian",
    "setblock 24 -64 -8 minecraft:bedrock",
    "setblock 24 -64 8 minecraft:obsidian",
    "setblock 24 -64 8 minecraft:bedrock",
    "setblock 40 -64 -8 minecraft:obsidian",
    "setblock 40 -64 -8 minecraft:bedrock",
    "setblock 40 -64 8 minecraft:obsidian",
    "setblock 40 -64 8 minecraft:bedrock",
];
const CAVE: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule mob_drops false",
    "gamemode survival",
    "tp @s 12.5 -60 0.5 -90 0",
    "tick freeze",
    "fill 22 -60 -2 30 -56 2 minecraft:glass hollow",
    "setblock 26 -57 0 minecraft:stone",
];
const SLEEPER: &str =
    "summon bat 26.5 -58 0.5 {PersistenceRequired:1b,BatFlags:1b,Rotation:[0f,0f]}";
const SLEEP_TICKS: u64 = 40;
const VISIT: &[&str] = &["tp @s 23.5 -59 0.5 -90 0"];
const WAKE_TICKS: u64 = 1;
const WAKE_CHECKS: &[&str] = &[
    "execute if entity @e[type=bat,nbt={BatFlags:0b}]",
    "kill @e[type=bat]",
];
const FLIGHT: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule mob_drops false",
    "gamemode creative",
    "tp @s 12.5 -60 0.5 -90 0",
    "tick freeze",
    "fill 22 -60 -3 30 -54 3 minecraft:glass hollow",
];
const FLYER: &str =
    "summon bat 26.5 -57 0.5 {Silent:1b,PersistenceRequired:1b,BatFlags:0b,Rotation:[0f,0f]}";
const FLIGHT_TICKS: u64 = 60;
const FLIGHT_CHECKS: &[&str] = &["execute if entity @e[type=bat,nbt={BatFlags:0b}]"];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scattered_scenarios(
        (vanilla, None),
        (ours, None),
        "bats",
        &[(OPERATOR, roost), (OPERATOR, wake), (OPERATOR, flight)],
    )
}

fn roost(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    commands::run(session, ROOST);
    let summoned = synced_command(session, HANGING, SETTLE);
    commands::run(session, ROOSTERS);
    step_ticks_in_phase(session, summoned, SETTLE_TICKS);
    commands::run(session, HURTS);
    step_ticks_in_phase(session, summoned, FALL_TICKS);
    commands::run(session, KILLS);
    step_ticks_in_phase(session, summoned, DYING_TICKS);
    commands::run(session, CLEAR);
    step_ticks_in_phase(session, summoned, DYING_TICKS);
    commands::run(session, RESAVE);
}

fn wake(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    commands::run(session, CAVE);
    let summoned = synced_command(session, SLEEPER, SETTLE);
    step_ticks_in_phase(session, summoned, SLEEP_TICKS);
    commands::run(session, VISIT);
    step_ticks_in_phase(session, summoned, WAKE_TICKS);
    commands::run(session, WAKE_CHECKS);
    step_ticks_in_phase(session, summoned, DYING_TICKS);
    commands::run(session, RESAVE);
}

fn flight(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    commands::run(session, FLIGHT);
    let summoned = synced_command(session, FLYER, SETTLE);
    step_ticks_in_phase(session, summoned, FLIGHT_TICKS);
    commands::run(session, FLIGHT_CHECKS);
    commands::run(session, CLEAR);
    step_ticks_in_phase(session, summoned, DYING_TICKS);
    commands::run(session, RESAVE);
}
