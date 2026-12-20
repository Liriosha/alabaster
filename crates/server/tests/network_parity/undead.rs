use std::net::SocketAddr;
use std::time::Duration;

use super::farm::{alone, commands};
use super::party::{Party, compare_parties};

const SETTLE: Duration = Duration::from_millis(1500);
const DYING: Duration = Duration::from_millis(3500);
const SUNBURN: Duration = Duration::from_millis(10000);
const NIGHT: &[&str] = &[
    "difficulty normal",
    "gamerule advance_time false",
    "time set midnight",
];
const DAY: &[&str] = &["time set noon"];
const SAVED: &[&str] = &[
    "summon zombie ~3 ~ ~ {NoAI:1b,Silent:1b}",
    "summon zombie ~3 ~ ~2 {NoAI:1b,IsBaby:1b,CanBreakDoors:1b,InWaterTime:40,DrownedConversionTime:-1,CanPickUpLoot:1b}",
    r#"summon husk ~-3 ~ ~2 {NoAI:1b,Silent:1b,IsBaby:0b,DrownedConversionTime:120,LeftHanded:1b,CustomName:"Dusty"}"#,
    r#"summon zombie ~-3 ~ ~-2 {NoAI:1b,Silent:1b,equipment:{head:{id:"minecraft:carved_pumpkin"}},Rotation:[30f,0f]}"#,
];
const SUNLIGHT: &[&str] = &[
    r#"summon zombie ~5 ~ ~5 {NoAI:1b,Silent:1b,Health:0.5f,DeathLootTable:"minecraft:empty"}"#,
    r#"summon husk ~-5 ~ ~5 {NoAI:1b,Silent:1b,Health:0.5f,DeathLootTable:"minecraft:empty"}"#,
    r#"summon zombie ~5 ~ ~-5 {NoAI:1b,Silent:1b,Health:0.5f,IsBaby:1b,DeathLootTable:"minecraft:empty"}"#,
    "setblock ~-5 ~2 ~-5 minecraft:stone",
    r#"summon zombie ~-5 ~ ~-5 {NoAI:1b,Silent:1b,Health:0.5f,DeathLootTable:"minecraft:empty"}"#,
];
const CLEANUP: &[&str] = &[
    "gamerule mob_drops false",
    "kill @e[type=husk]",
    "kill @e[type=zombie]",
    "gamerule mob_drops true",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), "undead", rise)
}

fn rise(party: &mut Party<'_>) {
    alone(party);
    commands(party, NIGHT, SETTLE);
    commands(party, SAVED, SETTLE);
    commands(party, CLEANUP, DYING);
    commands(party, DAY, SETTLE);
    commands(party, SUNLIGHT, SUNBURN);
}
