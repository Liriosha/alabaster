use std::net::SocketAddr;
use std::time::Duration;

use super::farm::{alone, commands};
use super::party::{Party, compare_parties};

const SETTLE: Duration = Duration::from_millis(1500);
const DYING: Duration = Duration::from_millis(3500);
const SETUP: &[&str] = &[
    "difficulty normal",
    "gamerule advance_time false",
    "time set midnight",
    "gamerule mob_drops false",
];
const SAVED: &[&str] = &[
    "summon spider ~3 ~ ~ {NoAI:1b,Silent:1b,Rotation:[90f,0f]}",
    r#"summon cave_spider ~3 ~ ~3 {NoAI:1b,Silent:1b,CustomName:"Webby",Rotation:[45f,0f]}"#,
];
const AFFECTED: &[&str] = &[
    "effect give @e[type=spider] minecraft:poison 10",
    "effect give @e[type=cave_spider] minecraft:poison 10",
    "effect give @e[type=cave_spider] minecraft:speed 10",
    "effect give @e[type=spider] minecraft:regeneration 10 1",
];
const RIDING: &[&str] = &[
    "tick freeze",
    r#"summon pig ~-3 ~ ~ {NoAI:1b,Silent:1b,Tags:["steed"],Passengers:[{id:"minecraft:spider",NoAI:1b,Silent:1b,Tags:["rider"]}]}"#,
    "tick step 2",
    "data get entity @e[tag=rider,limit=1] Pos",
    "kill @e[tag=steed]",
    "tick step 2",
    r#"summon chicken ~-3 ~ ~3 {NoAI:1b,Silent:1b,Tags:["steed"],Passengers:[{id:"minecraft:cave_spider",NoAI:1b,Silent:1b,Tags:["cave_rider"],attributes:[{id:"minecraft:scale",base:1.5d}]}]}"#,
    "tick step 2",
    "data get entity @e[tag=cave_rider,limit=1] Pos",
    "kill @e[tag=steed]",
    "tick step 2",
    r#"summon ravager ~-8 ~ ~ {NoAI:1b,Silent:1b,Tags:["steed"],Passengers:[{id:"minecraft:spider",NoAI:1b,Silent:1b,Tags:["wide_rider"]}]}"#,
    "tick step 2",
    "data get entity @e[tag=wide_rider,limit=1] Pos",
    "kill @e[tag=steed]",
    "tick step 2",
    "tick unfreeze",
];
const TOGETHER: &[&str] = &[
    "tick freeze",
    r#"summon pig ~-3 ~ ~-3 {NoAI:1b,Silent:1b,Tags:["steed"],Passengers:[{id:"minecraft:spider",NoAI:1b,Silent:1b,Tags:["crowd"]},{id:"minecraft:cave_spider",NoAI:1b,Silent:1b,Tags:["crowd"]},{id:"minecraft:spider",NoAI:1b,Silent:1b,Tags:["crowd"]}]}"#,
    "tick step 2",
    "data get entity @e[tag=crowd,type=cave_spider,limit=1] Pos",
    "kill @e[tag=steed]",
    "tick unfreeze",
];
const CLEANUP: &[&str] = &["kill @e[type=spider]", "kill @e[type=cave_spider]"];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), "spiders", crawl)
}

fn crawl(party: &mut Party<'_>) {
    alone(party);
    commands(party, SETUP, SETTLE);
    commands(party, SAVED, SETTLE);
    commands(party, AFFECTED, SETTLE);
    commands(party, RIDING, SETTLE);
    commands(party, TOGETHER, DYING);
    commands(party, CLEANUP, DYING);
}
