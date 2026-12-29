use std::net::SocketAddr;
use std::time::Duration;

use super::farm::{alone, commands};
use super::interaction::select;
use super::mobs::use_on;
use super::party::{Party, compare_parties};
use super::players::OPERATOR;

const SETTLE: Duration = Duration::from_millis(1500);
const DYING: Duration = Duration::from_millis(3500);
const FUSING: Duration = Duration::from_millis(6000);
const FLINT: i16 = 0;
const FIRE_CHARGES: i16 = 1;
const SETUP: &[&str] = &[
    "difficulty normal",
    "gamerule advance_time false",
    "time set midnight",
    "gamerule mob_griefing false",
    "gamerule mob_drops false",
    "clear @s",
    "give @s minecraft:flint_and_steel",
    "give @s minecraft:fire_charge 2",
];
const SAVED: &[&str] = &[
    "summon creeper ~5 ~ ~ {NoAI:1b,Silent:1b}",
    "summon creeper ~5 ~ ~3 {NoAI:1b,Silent:1b,powered:1b,Fuse:40s,ExplosionRadius:5b,Rotation:[90f,0f]}",
    r#"summon creeper ~5 ~ ~-3 {NoAI:1b,Silent:1b,Fuse:7,ExplosionRadius:2.9f,CustomName:"Sss"}"#,
];
const CLEANUP: &[&str] = &["kill @e[type=creeper]"];
const FUSED: &[&str] = &[
    "summon pig ~9 ~ ~6 {NoAI:1b,Silent:1b}",
    "summon creeper ~8 ~ ~6 {NoAI:1b,ignited:1b,Fuse:10s}",
];
const CHARGED: &[&str] = &[
    "summon pig ~16 ~ ~-6 {NoAI:1b,Silent:1b,Health:40f}",
    "summon creeper ~14 ~ ~-6 {NoAI:1b,Silent:1b,ignited:1b,powered:1b,Fuse:5s}",
];
const SKULLED: &[&str] = &[
    "gamerule mob_drops true",
    "summon zombie ~22 ~ ~-6 {NoAI:1b,Silent:1b,Health:1f}",
    "summon creeper ~20 ~ ~-6 {NoAI:1b,Silent:1b,ignited:1b,powered:1b,Fuse:5s}",
];
const LINGERED: &[&str] = &[
    "gamerule mob_drops false",
    "summon pig ~-9 ~ ~6 {NoAI:1b,Silent:1b,Health:40f}",
    r#"summon creeper ~-8 ~ ~6 {NoAI:1b,Silent:1b,ignited:1b,Fuse:5s,active_effects:[{id:"minecraft:speed",amplifier:1b,duration:2400,show_particles:1b}]}"#,
];
const PARKED: &[&str] = &[
    "summon minecart ~-16 ~ ~-8",
    "summon oak_boat ~-16 ~ ~-10",
    "summon creeper ~-15 ~ ~-9 {NoAI:1b,Silent:1b,ignited:1b,Fuse:5s}",
];
const STILL_PARKED: &[&str] = &[
    "execute if entity @e[type=minecart]",
    "execute if entity @e[type=oak_boat]",
];
const TO_IGNITE: &[&str] = &[
    "summon creeper ~2 ~ ~ {NoAI:1b,Silent:1b,Fuse:100s}",
    "summon creeper ~2 ~ ~1 {NoAI:1b,Fuse:100s}",
];
const LEAVE: &[&str] = &["tp @s ~-14 ~ ~"];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), "creepers", hiss)
}

fn hiss(party: &mut Party<'_>) {
    alone(party);
    commands(party, SETUP, SETTLE);
    commands(party, SAVED, SETTLE);
    commands(party, CLEANUP, DYING);
    commands(party, FUSED, FUSING);
    commands(party, CHARGED, FUSING);
    commands(party, SKULLED, FUSING);
    commands(party, LINGERED, FUSING);
    commands(party, PARKED, FUSING);
    commands(party, STILL_PARKED, SETTLE);
    let creepers = commands(party, TO_IGNITE, SETTLE);
    party.step_for(
        OPERATOR,
        "lights a creeper with flint and steel",
        &[select(FLINT), use_on(creepers[0])],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "lights a creeper with a fire charge",
        &[select(FIRE_CHARGES), use_on(creepers[1])],
        SETTLE,
    );
    commands(party, LEAVE, FUSING);
}
