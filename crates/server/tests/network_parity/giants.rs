use std::net::SocketAddr;
use std::time::Duration;

use super::farm::{alone, commands};
use super::party::{Party, compare_parties};

pub const GROUP: &str = "giants";

const SETTLE: Duration = Duration::from_millis(1000);
const DYING: Duration = Duration::from_millis(3000);
const NIGHT: &[&str] = &[
    "difficulty normal",
    "gamerule advance_time false",
    "time set midnight",
];
const SAVED: &[&str] = &[
    "summon giant ~8 ~ ~ {NoAI:1b,UUID:[I;7,13,1,1],Tags:[\"still\"]}",
    "summon giant ~8 ~ ~8 {NoAI:1b,Silent:1b,UUID:[I;7,13,1,2],Rotation:[45f,0f],Tags:[\"quiet\"]}",
    r#"summon giant ~-8 ~ ~ {PersistenceRequired:1b,UUID:[I;7,13,1,3],CustomName:"Tall",Tags:["awake"]}"#,
];
const LOOKS: &[&str] = &[
    "attribute @e[tag=still,limit=1] minecraft:max_health get",
    "attribute @e[tag=still,limit=1] minecraft:movement_speed get",
    "attribute @e[tag=still,limit=1] minecraft:attack_damage get",
    "attribute @e[tag=still,limit=1] minecraft:camera_distance get",
    "data get entity @e[tag=still,limit=1] Health",
];
const HURT: &[&str] = &[
    "damage @e[tag=still,limit=1] 10 minecraft:generic",
    "damage @e[tag=quiet,limit=1] 10 minecraft:generic",
    "damage @e[tag=awake,limit=1] 10 minecraft:generic",
    "data get entity @e[tag=awake,limit=1] Health",
];
const CLEANUP: &[&str] = &["kill @e[tag=still]", "kill @e[tag=quiet]"];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), GROUP, tower)
}

fn tower(party: &mut Party<'_>) {
    alone(party);
    commands(party, NIGHT, SETTLE);
    commands(party, SAVED, SETTLE);
    commands(party, LOOKS, SETTLE);
    commands(party, HURT, SETTLE);
    commands(party, CLEANUP, DYING);
}
