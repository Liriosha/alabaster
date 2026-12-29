use std::net::SocketAddr;
use std::time::Duration;

use super::farm::{alone, commands, freeze};
use super::party::{Party, compare_parties};
use super::players::OPERATOR;
use super::spawned::type_id;

const CHICKEN: &str = "minecraft:chicken";
const SETTLE: Duration = Duration::from_millis(1500);
const DYING: Duration = Duration::from_millis(3500);

const HERD: &[&str] = &[
    r#"summon enderman ~3 ~ ~3 {NoAI:1b,Silent:1b,UUID:[I;9,9,9,1],Rotation:[0f,0f],attributes:[{id:"minecraft:movement_speed",base:0.3d}],carriedBlockState:"minecraft:grass_block",Tags:["carrier"]}"#,
    r#"summon enderman ~3 ~ ~-3 {NoAI:1b,Silent:1b,UUID:[I;9,9,9,2],Rotation:[0f,0f],attributes:[{id:"minecraft:movement_speed",base:0.3d}],carriedBlockState:{id:"minecraft:oak_log",properties:{axis:"z"}},Tags:["log"]}"#,
    r#"summon enderman ~-3 ~ ~3 {NoAI:1b,Silent:1b,UUID:[I;9,9,9,3],Rotation:[0f,0f],attributes:[{id:"minecraft:movement_speed",base:0.3d}],carriedBlockState:{Name:"minecraft:air"},Tags:["airy"]}"#,
    r#"summon enderman ~-3 ~ ~-3 {NoAI:1b,Silent:1b,UUID:[I;9,9,9,4],Rotation:[0f,0f],attributes:[{id:"minecraft:movement_speed",base:0.3d}],anger_end_time:5L,angry_at:[I;1,2,3,4],Tags:["grudge"]}"#,
    r#"summon enderman ~6 ~ ~5 {NoAI:1b,Silent:1b,UUID:[I;9,9,9,14],Rotation:[0f,0f],attributes:[{id:"minecraft:movement_speed",base:0.3d}],carriedBlockState:{Name:"minecraft:stone"},Tags:["stale"]}"#,
    r#"summon enderman ~6 ~ ~ {NoAI:1b,Silent:1b,UUID:[I;9,9,9,5],Rotation:[0f,0f],attributes:[{id:"minecraft:movement_speed",base:0.3d}],Tags:["hit"]}"#,
    r#"summon minecart ~-7 ~ ~ {UUID:[I;9,9,9,6],Passengers:[{id:"minecraft:enderman",NoAI:1b,Silent:1b,UUID:[I;9,9,9,7],Rotation:[0f,0f],Tags:["rider"]}]}"#,
    r#"summon minecart ~ ~ ~-8 {UUID:[I;9,9,9,8],Passengers:[{id:"minecraft:enderman",NoAI:1b,Silent:1b,UUID:[I;9,9,9,9],Rotation:[0f,0f],Tags:["soaked"]}]}"#,
    r#"summon minecart ~ ~ ~8 {UUID:[I;9,9,9,10],Passengers:[{id:"minecraft:enderman",NoAI:1b,Silent:1b,UUID:[I;9,9,9,11],Rotation:[0f,0f],Tags:["harmed"]}]}"#,
];
const BEARER: &str = r#"summon enderman ~-6 ~ ~-6 {NoAI:1b,Silent:1b,UUID:[I;9,9,9,15],Rotation:[0f,0f],DeathLootTable:"minecraft:empty",Tags:["bearer"],Passengers:[{id:"minecraft:chicken",NoAI:1b,Silent:1b,UUID:[I;9,9,9,16],DeathLootTable:"minecraft:empty",Tags:["borne"]}]}"#;
const BORNE: &[&str] = &[
    "damage @e[tag=bearer,limit=1] 3 minecraft:arrow at ~ ~ ~",
    "execute at @e[tag=bearer] if entity @e[tag=borne,distance=..3]",
    "tp @e[tag=bearer] ~-6 ~ ~-6",
    "kill @e[tag=borne]",
    "kill @e[tag=bearer]",
];
const BLOWS: &[&str] = &[
    "damage @e[tag=hit,limit=1] 2 minecraft:player_attack by @s",
    "damage @e[tag=rider,limit=1] 3 minecraft:arrow at ~ ~ ~",
    "tick step 2",
];
const SPLASHES: &[&str] = &[
    r#"summon splash_potion ~1 ~5 ~-8 {UUID:[I;9,9,9,12],Item:{id:"minecraft:splash_potion",count:1,components:{"minecraft:potion_contents":{potion:"minecraft:water"}}},Motion:[0.0d,-0.5d,0.0d]}"#,
    r#"summon splash_potion ~1 ~5 ~8 {UUID:[I;9,9,9,13],Item:{id:"minecraft:splash_potion",count:1,components:{"minecraft:potion_contents":{potion:"minecraft:harming"}}},Motion:[0.0d,-0.5d,0.0d]}"#,
    "tick step 10",
];
const LOOKS: &[&str] = &[
    "data get entity @e[tag=carrier,limit=1] carriedBlockState",
    "data get entity @e[tag=log,limit=1] carriedBlockState",
    "data get entity @e[tag=airy,limit=1] carriedBlockState",
    "data get entity @e[tag=stale,limit=1] carriedBlockState",
    "data get entity @e[tag=grudge,limit=1] anger_end_time",
    "data get entity @e[tag=grudge,limit=1] angry_at",
    "data get entity @e[tag=hit,limit=1] Health",
    "data get entity @e[tag=rider,limit=1] Health",
    "data get entity @e[tag=soaked,limit=1] Health",
    "data get entity @e[tag=harmed,limit=1] Health",
];
const KILLS: &[&str] = &["kill @e[tag=carrier,limit=1]"];
const CAGE: &[&str] = &[
    "worldborder center ~ ~",
    "worldborder set 3",
    r#"summon enderman ~ ~ ~ {NoAI:1b,Silent:1b,UUID:[I;9,9,9,17],Rotation:[0f,0f],Tags:["caged"]}"#,
    "summon oak_boat ~0.75 ~ ~0.75 {UUID:[I;9,9,9,18]}",
    "summon oak_boat ~0.75 ~ ~-0.75 {UUID:[I;9,9,9,19]}",
    "summon oak_boat ~-0.75 ~ ~0.75 {UUID:[I;9,9,9,20]}",
    "summon oak_boat ~-0.75 ~ ~-0.75 {UUID:[I;9,9,9,21]}",
    "damage @e[tag=caged,limit=1] 3 minecraft:arrow at ~ ~ ~",
    "data get entity @e[tag=caged,limit=1] Pos",
    "kill @e[type=oak_boat]",
    "worldborder set 59999968",
    "worldborder center 0 0",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), "endermen", haunt)
}

fn haunt(party: &mut Party<'_>) {
    alone(party);
    freeze(party);
    commands(party, HERD, SETTLE);
    commands(party, BLOWS, SETTLE);
    commands(party, SPLASHES, SETTLE);
    commands(party, LOOKS, SETTLE);
    commands(party, KILLS, DYING);
    let bearer = commands(party, &[BEARER], SETTLE);
    let transcript = &mut party.session(OPERATOR).transcript;
    transcript.hidden_movers.extend(bearer);
    transcript.hidden_mover_kinds.push(type_id(CHICKEN));
    commands(party, BORNE, DYING);
    commands(party, CAGE, SETTLE);
}
