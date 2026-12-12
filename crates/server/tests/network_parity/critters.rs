use std::net::SocketAddr;
use std::time::Duration;

use super::farm::{alone, commands};
use super::party::{Party, compare_parties};

const SETTLE: Duration = Duration::from_millis(1500);
const DYING: Duration = Duration::from_millis(3500);
const NIGHT: &[&str] = &[
    "difficulty normal",
    "gamerule advance_time false",
    "time set midnight",
];
const SAVED: &[&str] = &[
    "summon endermite ~3 ~ ~ {NoAI:1b,Silent:1b}",
    "summon endermite ~3 ~ ~2 {NoAI:1b,Silent:1b,Lifetime:7,Rotation:[45f,0f]}",
    r#"summon endermite ~-3 ~ ~2 {NoAI:1b,Silent:1b,Lifetime:2399,PersistenceRequired:1b,CustomName:"Mite"}"#,
];
const EXPIRING: &[&str] = &["summon endermite ~-3 ~ ~-2 {NoAI:1b,Silent:1b,Lifetime:2380}"];
const CLEANUP: &[&str] = &[
    "gamerule mob_drops false",
    "kill @e[type=endermite,name=!Mite]",
    "gamerule mob_drops true",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), "critters", crawl)
}

fn crawl(party: &mut Party<'_>) {
    alone(party);
    commands(party, NIGHT, SETTLE);
    commands(party, SAVED, SETTLE);
    commands(party, EXPIRING, SETTLE);
    commands(party, CLEANUP, DYING);
}
