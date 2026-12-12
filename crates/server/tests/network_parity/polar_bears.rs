use std::net::SocketAddr;
use std::time::Duration;

use super::farm::{alone, commands, freeze};
use super::interaction::select;
use super::mobs::use_on;
use super::party::{Party, compare_parties};
use super::players::OPERATOR;

const SETTLE: Duration = Duration::from_millis(1500);
const DYING: Duration = Duration::from_millis(3500);
const EGG: i16 = 0;
const EMPTY: i16 = 8;

const SETUP: &[&str] = &["give @s minecraft:polar_bear_spawn_egg"];
const FLOE: &[&str] = &[
    "summon polar_bear ~3 ~ ~3 {NoAI:1b,UUID:[I;9,9,8,1],Rotation:[0f,0f],attributes:[{id:\"minecraft:movement_speed\",base:0.25d}],Tags:[\"mother\"]}",
    "summon polar_bear ~3 ~ ~-3 {NoAI:1b,UUID:[I;9,9,8,2],Rotation:[0f,0f],attributes:[{id:\"minecraft:movement_speed\",base:0.25d}],anger_end_time:5L,angry_at:[I;1,2,3,4],Tags:[\"grudge\"]}",
    "summon polar_bear ~6 ~ ~ {NoAI:1b,UUID:[I;9,9,8,3],Rotation:[0f,0f],attributes:[{id:\"minecraft:movement_speed\",base:0.25d}],Age:-24000,Tags:[\"cub\"]}",
    "summon polar_bear ~7 ~ ~-4 {NoAI:1b,UUID:[I;9,9,8,4],Rotation:[0f,0f],attributes:[{id:\"minecraft:movement_speed\",base:0.25d}],Silent:1b,Tags:[\"hit\"]}",
    "summon polar_bear ~7 ~ ~4 {NoAI:1b,UUID:[I;9,9,8,5],Rotation:[0f,0f],attributes:[{id:\"minecraft:movement_speed\",base:0.25d}],Silent:1b,Tags:[\"doomed\"]}",
];
const BLOWS: &[&str] = &["damage @e[tag=hit,limit=1] 2 minecraft:player_attack by @s"];
const KILLS: &[&str] = &["kill @e[tag=doomed,limit=1]"];
const THAW: &[&str] = &[
    "data merge entity @e[tag=mother,limit=1] {Silent:1b}",
    "data merge entity @e[tag=grudge,limit=1] {Silent:1b}",
    "data merge entity @e[tag=cub,limit=1] {Silent:1b}",
    "tick step 2",
];
const LOOKS: &[&str] = &[
    "data get entity @e[tag=mother,limit=1] anger_end_time",
    "data get entity @e[tag=grudge,limit=1] anger_end_time",
    "data get entity @e[tag=grudge,limit=1] angry_at",
    "data get entity @e[tag=cub,limit=1] Age",
    "data get entity @e[tag=hit,limit=1] Health",
    "data get entity @e[tag=hit,limit=1] angry_at",
    "data get entity @e[type=polar_bear,tag=!mother,tag=!grudge,tag=!cub,tag=!hit,limit=1] Age",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), "polar_bears", floe)
}

fn floe(party: &mut Party<'_>) {
    alone(party);
    commands(party, SETUP, SETTLE);
    freeze(party);
    let bears = commands(party, FLOE, SETTLE);
    party.step_for(
        OPERATOR,
        "taps a bear",
        &[select(EMPTY), use_on(bears[0])],
        SETTLE,
    );
    commands(party, BLOWS, SETTLE);
    commands(party, KILLS, DYING);
    commands(party, THAW, SETTLE);
    party.step_for(
        OPERATOR,
        "hatches a cub",
        &[select(EGG), use_on(bears[0])],
        SETTLE,
    );
    commands(party, LOOKS, SETTLE);
}
