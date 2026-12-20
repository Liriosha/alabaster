use std::net::SocketAddr;
use std::time::Duration;

use super::farm::{alone, commands, freeze};
use super::party::{Party, compare_parties};

pub const GROUP: &str = "phantoms";

const SETTLE: Duration = Duration::from_millis(1000);
const DYING: Duration = Duration::from_millis(3000);
const NIGHT: &[&str] = &[
    "difficulty normal",
    "gamerule advance_time false",
    "time set midnight",
];
const SAVED: &[&str] = &[
    "summon phantom ~8 ~2 ~ {NoAI:1b,UUID:[I;7,14,1,1],Tags:[\"small\",\"kept\"]}",
    "summon phantom ~8 ~2 ~8 {NoAI:1b,Silent:1b,UUID:[I;7,14,1,2],size:3,anchor_pos:[I;1,70,3],Tags:[\"big\",\"kept\"]}",
    "summon phantom ~-8 ~2 ~ {NoAI:1b,UUID:[I;7,14,1,3],size:100,Rotation:[45f,0f],Tags:[\"huge\",\"kept\"]}",
];
const LOOKS: &[&str] = &[
    "attribute @e[tag=small,limit=1] minecraft:attack_damage get",
    "attribute @e[tag=small,limit=1] minecraft:max_health get",
    "attribute @e[tag=small,limit=1] minecraft:follow_range get",
    "data get entity @e[tag=small,limit=1] size",
    "data get entity @e[tag=small,limit=1] anchor_pos",
    "attribute @e[tag=big,limit=1] minecraft:attack_damage get",
    "data get entity @e[tag=big,limit=1] size",
    "data get entity @e[tag=big,limit=1] anchor_pos",
    "attribute @e[tag=huge,limit=1] minecraft:attack_damage get",
    "data get entity @e[tag=huge,limit=1] size",
    "execute positioned ~8.6 ~2.1 ~ if entity @e[tag=small,dx=0,dy=0,dz=0]",
    "execute positioned ~8.6 ~2.1 ~8 if entity @e[tag=big,dx=0,dy=0,dz=0]",
];
const RESIZED: &[&str] = &[
    "data merge entity @e[tag=big,limit=1] {size:0}",
    "attribute @e[tag=big,limit=1] minecraft:attack_damage get",
    "execute positioned ~8.6 ~2.1 ~8 if entity @e[tag=big,dx=0,dy=0,dz=0]",
    "data merge entity @e[tag=small,limit=1] {size:2}",
    "attribute @e[tag=small,limit=1] minecraft:attack_damage get",
    "execute positioned ~8.6 ~2.1 ~ if entity @e[tag=small,dx=0,dy=0,dz=0]",
    "data merge entity @e[tag=small,limit=1] {size:2}",
    "attribute @e[tag=small,limit=1] minecraft:attack_damage get",
];
const FRESH: &[&str] = &[
    "summon phantom ~ ~12 ~",
    "data get entity @e[type=phantom,tag=!kept,limit=1] anchor_pos",
    "data get entity @e[type=phantom,tag=!kept,limit=1] size",
    "kill @e[type=phantom,tag=!kept]",
    "tick unfreeze",
];
const HURT: &[&str] = &[
    "damage @e[tag=small,limit=1] 5 minecraft:generic",
    "damage @e[tag=big,limit=1] 5 minecraft:generic",
    "data get entity @e[tag=small,limit=1] Health",
];
const CLEANUP: &[&str] = &[
    "kill @e[tag=small]",
    "kill @e[tag=big]",
    "kill @e[tag=huge]",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), GROUP, flock)
}

fn flock(party: &mut Party<'_>) {
    alone(party);
    commands(party, NIGHT, SETTLE);
    commands(party, SAVED, SETTLE);
    commands(party, LOOKS, SETTLE);
    commands(party, RESIZED, SETTLE);
    freeze(party);
    commands(party, FRESH, SETTLE);
    commands(party, HURT, SETTLE);
    commands(party, CLEANUP, DYING);
}
