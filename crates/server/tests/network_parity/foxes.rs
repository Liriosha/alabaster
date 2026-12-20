use std::net::SocketAddr;
use std::time::Duration;

use super::farm::{alone, commands, freeze};
use super::interaction::select;
use super::mobs::use_on;
use super::party::{Party, compare_parties};
use super::players::OPERATOR;

const SETTLE: Duration = Duration::from_millis(1500);
const DYING: Duration = Duration::from_millis(3500);
const BERRIES: i16 = 0;
const EGG: i16 = 1;
const EMPTY: i16 = 8;

const SETUP: &[&str] = &[
    "give @s minecraft:sweet_berries 4",
    "give @s minecraft:fox_spawn_egg",
];
const DEN: &[&str] = &[
    "summon fox ~2 ~ ~3 {NoAI:1b,UUID:[I;9,9,7,1],Rotation:[0f,0f],attributes:[{id:\"minecraft:movement_speed\",base:0.3d}],Tags:[\"red\"]}",
    "summon fox ~2 ~ ~-3 {NoAI:1b,UUID:[I;9,9,7,2],Rotation:[0f,0f],attributes:[{id:\"minecraft:movement_speed\",base:0.3d}],Type:\"snow\",Sleeping:1b,Trusted:[[I;1,2,3,4]],Tags:[\"snow\"]}",
    "summon fox ~5 ~ ~ {NoAI:1b,UUID:[I;9,9,7,3],Rotation:[0f,0f],attributes:[{id:\"minecraft:movement_speed\",base:0.3d}],Age:-24000,Sitting:1b,Tags:[\"cub\"]}",
    "summon fox ~5 ~ ~-4 {NoAI:1b,UUID:[I;9,9,7,4],Rotation:[0f,0f],attributes:[{id:\"minecraft:movement_speed\",base:0.3d}],Crouching:1b,Silent:1b,Tags:[\"doomed\"],equipment:{mainhand:{id:\"minecraft:emerald\",count:1}}}",
    "summon fox ~8 ~ ~5 {NoAI:1b,UUID:[I;9,9,7,5],Rotation:[0f,0f],attributes:[{id:\"minecraft:movement_speed\",base:0.3d}],CanPickUpLoot:1b,Tags:[\"forager\"]}",
];
const LOOT: &[&str] = &[
    "summon item ~8 ~ ~5 {UUID:[I;9,9,7,6],Item:{id:\"minecraft:egg\",count:2},PickupDelay:0s,Motion:[0d,0d,0d]}",
];
const FORAGE: &[&str] = &[
    "data merge entity @e[tag=red,limit=1] {Silent:1b}",
    "data merge entity @e[tag=snow,limit=1] {Silent:1b}",
    "data merge entity @e[tag=cub,limit=1] {Silent:1b}",
    "data merge entity @e[tag=forager,limit=1] {Silent:1b}",
    "tick step 3",
];
const KILLS: &[&str] = &["kill @e[tag=doomed,limit=1]"];
const LOOKS: &[&str] = &[
    "data get entity @e[tag=red,limit=1] InLove",
    "data get entity @e[tag=red,limit=1] Type",
    "data get entity @e[tag=snow,limit=1] Type",
    "data get entity @e[tag=snow,limit=1] Sleeping",
    "data get entity @e[tag=snow,limit=1] Trusted",
    "data get entity @e[tag=cub,limit=1] Age",
    "data get entity @e[tag=cub,limit=1] Sitting",
    "data get entity @e[tag=forager,limit=1] equipment",
    "data get entity @e[tag=forager,limit=1] drop_chances",
    "data get entity @e[type=fox,tag=!red,tag=!snow,tag=!cub,tag=!forager,limit=1] Trusted",
    "data get entity @e[type=fox,tag=!red,tag=!snow,tag=!cub,tag=!forager,limit=1] Age",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), "foxes", den)
}

fn den(party: &mut Party<'_>) {
    alone(party);
    commands(party, SETUP, SETTLE);
    freeze(party);
    let foxes = commands(party, DEN, SETTLE);
    party.step_for(
        OPERATOR,
        "feeds a red fox",
        &[select(BERRIES), use_on(foxes[0])],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "feeds a sleeping fox",
        &[use_on(foxes[1])],
        SETTLE,
    );
    party.step_for(OPERATOR, "feeds a cub", &[use_on(foxes[2])], SETTLE);
    party.step_for(
        OPERATOR,
        "taps a fox",
        &[select(EMPTY), use_on(foxes[0])],
        SETTLE,
    );
    commands(party, LOOT, SETTLE);
    commands(party, FORAGE, SETTLE);
    commands(party, KILLS, DYING);
    party.step_for(
        OPERATOR,
        "hatches a fox kit",
        &[select(EGG), use_on(foxes[0])],
        SETTLE,
    );
    commands(party, LOOKS, SETTLE);
}
