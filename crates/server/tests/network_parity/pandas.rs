use std::net::SocketAddr;
use std::time::Duration;

use super::farm::{alone, commands, freeze};
use super::interaction::select;
use super::mobs::use_on;
use super::party::{Party, compare_parties};
use super::players::OPERATOR;

const SETTLE: Duration = Duration::from_millis(1500);
const DYING: Duration = Duration::from_millis(3500);
const BAMBOO: i16 = 0;
const EMPTY: i16 = 8;

const SETUP: &[&str] = &["give @s minecraft:bamboo 8"];
const GROVE: &[&str] = &[
    "summon panda ~3 ~ ~3 {NoAI:1b,UUID:[I;9,9,9,1],Rotation:[0f,0f],attributes:[{id:\"minecraft:movement_speed\",base:0.15d}],MainGene:\"lazy\",HiddenGene:\"brown\",Tags:[\"lover\"]}",
    "summon panda ~3 ~ ~-3 {NoAI:1b,UUID:[I;9,9,9,2],Rotation:[0f,0f],attributes:[{id:\"minecraft:movement_speed\",base:0.15d}],Age:-24000,MainGene:\"weak\",HiddenGene:\"weak\",Tags:[\"cub\"]}",
    "summon panda ~-3 ~ ~3 {NoAI:1b,UUID:[I;9,9,9,3],Rotation:[0f,0f],attributes:[{id:\"minecraft:movement_speed\",base:0.15d}],Age:6000,MainGene:\"worried\",HiddenGene:\"aggressive\",Silent:1b,Tags:[\"eater\"]}",
    "summon panda ~-3 ~ ~-3 {NoAI:1b,UUID:[I;9,9,9,4],Rotation:[0f,0f],attributes:[{id:\"minecraft:movement_speed\",base:0.15d}],Age:6000,Silent:1b,Tags:[\"hit\"]}",
    "summon panda ~7 ~ ~4 {NoAI:1b,UUID:[I;9,9,9,5],Rotation:[0f,0f],attributes:[{id:\"minecraft:movement_speed\",base:0.15d}],Silent:1b,Tags:[\"doomed\"]}",
    "summon panda ~ ~ ~5 {NoAI:1b,UUID:[I;9,9,9,6],Rotation:[0f,0f],attributes:[{id:\"minecraft:movement_speed\",base:0.15d}],Age:6000,MainGene:\"brown\",HiddenGene:\"brown\",CanPickUpLoot:1b,Tags:[\"forager\"]}",
];
const LOOT: &[&str] = &[
    "summon item ~ ~ ~5 {UUID:[I;9,9,9,7],Item:{id:\"minecraft:bamboo\",count:3},PickupDelay:0s,Motion:[0d,0d,0d]}",
    "summon item ~ ~ ~5 {UUID:[I;9,9,9,8],Item:{id:\"minecraft:cake\",count:1},PickupDelay:0s,Motion:[0d,0d,0d]}",
];
const BLOWS: &[&str] = &["damage @e[tag=hit,limit=1] 2 minecraft:player_attack by @s"];
const KILLS: &[&str] = &["kill @e[tag=doomed,limit=1]"];
const MUNCH: &[&str] = &[
    "data merge entity @e[tag=lover,limit=1] {Silent:1b}",
    "data merge entity @e[tag=cub,limit=1] {Silent:1b}",
    "data merge entity @e[tag=forager,limit=1] {Silent:1b}",
    "tick step 6",
];
const DANDELION: &[&str] =
    &["item replace entity @s weapon.mainhand with minecraft:golden_dandelion 2"];
const LOCKED: &[&str] = &[
    "data get entity @e[tag=cub,limit=1] AgeLocked",
    "data get entity @e[tag=cub,limit=1] PersistenceRequired",
    "data get entity @e[tag=cub,limit=1] Age",
];
const LOOKS: &[&str] = &[
    "data get entity @e[tag=lover,limit=1] InLove",
    "data get entity @e[tag=lover,limit=1] MainGene",
    "data get entity @e[tag=lover,limit=1] HiddenGene",
    "data get entity @e[tag=cub,limit=1] Age",
    "data get entity @e[tag=eater,limit=1] equipment",
    "data get entity @e[tag=hit,limit=1] equipment",
    "data get entity @e[tag=hit,limit=1] Health",
    "data get entity @e[tag=forager,limit=1] equipment",
    "data get entity @e[tag=forager,limit=1] drop_chances",
    "data get entity @e[type=item,limit=1,sort=nearest] Item",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), "pandas", grove)
}

fn grove(party: &mut Party<'_>) {
    alone(party);
    commands(party, SETUP, SETTLE);
    freeze(party);
    let pandas = commands(party, GROVE, SETTLE);
    party.step_for(
        OPERATOR,
        "feeds a panda",
        &[select(BAMBOO), use_on(pandas[0])],
        SETTLE,
    );
    party.step_for(OPERATOR, "feeds a cub", &[use_on(pandas[1])], SETTLE);
    party.step_for(
        OPERATOR,
        "feeds a panda that can't breed",
        &[use_on(pandas[2])],
        SETTLE,
    );
    party.step_for(OPERATOR, "feeds another", &[use_on(pandas[3])], SETTLE);
    party.step_for(
        OPERATOR,
        "taps a sitting panda",
        &[select(EMPTY), use_on(pandas[2])],
        SETTLE,
    );
    commands(party, BLOWS, SETTLE);
    commands(party, KILLS, DYING);
    commands(party, LOOT, SETTLE);
    commands(party, MUNCH, SETTLE);
    party.step_for(
        OPERATOR,
        "feeds the forager",
        &[select(BAMBOO), use_on(pandas[5])],
        SETTLE,
    );
    commands(party, LOOKS, SETTLE);
    commands(party, DANDELION, SETTLE);
    party.step_for(
        OPERATOR,
        "locks the cub's age",
        &[use_on(pandas[1])],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "can't lock it again while it sparkles",
        &[use_on(pandas[1])],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "offers a golden dandelion to a grown panda",
        &[use_on(pandas[0])],
        SETTLE,
    );
    commands(party, LOCKED, SETTLE);
}
