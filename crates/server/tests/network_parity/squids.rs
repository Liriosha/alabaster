use std::net::SocketAddr;
use std::time::Duration;

use calcite_data::packets::play::clientbound as play_out;
use calcite_data::registry;
use calcite_protocol::Reader;

use super::commands;
use super::join::{Session, Transcript};
use super::normalize::hex;
use super::players::OPERATOR;
use super::scenario::compare_scattered_scenarios;
use super::spawned::type_id;

const SETTLE: Duration = Duration::from_millis(1500);
const DROWNING: Duration = Duration::from_millis(4000);
const DYING: Duration = Duration::from_millis(3500);
const PARTICLE_TYPES: &str = "minecraft:particle_type";
const INKS: [&str; 2] = ["minecraft:squid_ink", "minecraft:glow_squid_ink"];
const SQUID_KINDS: [&str; 2] = ["minecraft:squid", "minecraft:glow_squid"];
const PULSE_EVENT: u8 = 19;
const POSITION_BYTES: usize = 2 + 3 * 8;
const SPREAD_BYTES: usize = 3 * 4;

const POOL: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule mob_drops false",
    "gamemode creative",
    "tp @s 20.5 -60 0.5 -90 0",
    "fill 23 -63 -3 29 -61 3 minecraft:water",
];
const SQUIDS: &[&str] = &[
    "summon squid 25.5 -63 -0.5 {NoAI:1b,Silent:1b,Tags:[\"plain\"],Rotation:[0f,0f]}",
    r#"summon squid 27.5 -63 1.5 {NoAI:1b,Age:-24000,Health:4f,CustomName:"Inky",PersistenceRequired:1b,ForcedAge:3,Tags:["calf"],Rotation:[0f,0f]}"#,
    "summon glow_squid 25.5 -63 1.5 {NoAI:1b,Silent:1b,DarkTicksRemaining:30,Tags:[\"dim\"],Rotation:[0f,0f],UUID:[I;1,2,3,64]}",
    "summon glow_squid 27.5 -63 -0.5 {NoAI:1b,Age:-24000,AgeLocked:1b,Health:3f,Tags:[\"glow\"],Rotation:[0f,0f]}",
];
const HURTS: &[&str] = &[
    "damage @e[tag=plain,limit=1] 1 minecraft:generic by @s",
    "damage @e[tag=calf,limit=1] 1 minecraft:generic by @s",
    "damage @e[tag=dim,limit=1] 2 minecraft:generic by @s",
    "damage @e[tag=glow,limit=1] 1 minecraft:generic",
    "data get entity 00000001-0000-0002-0000-000300000040 DarkTicksRemaining",
];
const KILLS: &[&str] = &[
    "kill @e[tag=calf,limit=1]",
    "damage @e[tag=glow,limit=1] 5 minecraft:generic by @s",
];
const STRANDED: &[&str] = &[
    "summon squid 17.5 -60 3.5 {NoAI:1b,Silent:1b,Air:0s,Health:2f,Rotation:[0f,0f]}",
    "summon glow_squid 17.5 -60 -2.5 {NoAI:1b,Air:-10s,Health:2f,Rotation:[0f,0f]}",
];
const RESAVE: &[&str] = &[
    "kill @e[type=!player]",
    "setblock 24 -64 -8 minecraft:obsidian",
    "setblock 24 -64 -8 minecraft:bedrock",
    "setblock 24 -64 8 minecraft:obsidian",
    "setblock 24 -64 8 minecraft:bedrock",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scattered_scenarios((vanilla, None), (ours, None), "squids", &[(OPERATOR, pool)])
}

fn each(session: &mut Session, lines: &[&str], wait: Duration) {
    for line in lines {
        let _ = commands::synced_command(session, line, wait);
    }
}

fn pool(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    session
        .transcript
        .pulsing_kinds
        .extend(SQUID_KINDS.map(type_id));
    commands::run(session, POOL);
    each(session, SQUIDS, SETTLE);
    each(session, HURTS, SETTLE);
    each(session, KILLS, DYING);
    each(session, STRANDED, DROWNING);
    commands::run(session, RESAVE);
}

pub fn pulse(packet: &[u8], transcript: &Transcript) -> bool {
    if transcript.pulsing_kinds.is_empty() {
        return false;
    }
    let mut reader = Reader::new(packet);
    if reader.varint().ok() != Some(play_out::ENTITY_EVENT) {
        return false;
    }
    let Ok(entity) = reader.i32() else {
        return false;
    };
    let kind = transcript
        .spawned
        .iter()
        .rev()
        .find(|(id, _)| *id == entity)
        .map(|(_, kind)| *kind);
    reader.rest() == [PULSE_EVENT]
        && kind.is_some_and(|kind| transcript.pulsing_kinds.contains(&kind))
}

pub fn inked(packet: &[u8]) -> Option<String> {
    let mut reader = Reader::new(packet);
    reader.varint().ok()?;
    let particle = reader.varint().ok()?;
    let name = registry(PARTICLE_TYPES)?.name_of(usize::try_from(particle).ok()?)?;
    if !INKS.contains(&name) {
        return None;
    }
    let position = hex(reader.bytes(POSITION_BYTES).ok()?);
    reader.bytes(SPREAD_BYTES).ok()?;
    Some(format!(
        "level_particles {name} {position} spread masked {}",
        hex(reader.rest())
    ))
}
