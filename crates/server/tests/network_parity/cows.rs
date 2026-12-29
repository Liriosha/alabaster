use std::net::SocketAddr;
use std::time::Duration;

use super::farm::{commands, freeze, gather};
use super::interaction::select;
use super::mobs::use_on;
use super::party::{Party, compare_parties};
use super::players::OPERATOR;

const SETTLE: Duration = Duration::from_millis(1500);
const WALK: Duration = Duration::from_millis(4000);
const DYING: Duration = Duration::from_millis(3500);
const BUCKETS: i16 = 0;
const EMPTY: i16 = 3;
const BOWLS: i16 = 0;
const SHEARS: i16 = 1;
const MOOSHROOM_BUCKET: i16 = 2;
const TEMPTING: i16 = 5;
const MOOSHROOMS: &[&str] = &[
    "clear @s",
    "give @s minecraft:bowl 2",
    "give @s minecraft:shears",
    "give @s minecraft:bucket",
    "summon mooshroom ~4 ~ ~1 {NoAI:1b}",
    r#"summon mooshroom ~4 ~ ~-1 {NoAI:1b,Type:"brown",Age:-24000}"#,
    r#"summon mooshroom ~1.2 ~ ~ {NoAI:1b,Type:"brown",CustomName:"Shroom",Tags:["fungus"],Health:7f,PersistenceRequired:1b,Silent:1b}"#,
];
const FLOWERED: &[&str] = &[
    r#"summon mooshroom ~-2 ~ ~1.5 {NoAI:1b,Type:"brown",DeathLootTable:"minecraft:empty",Tags:["flowered","fed"]}"#,
    r#"summon mooshroom ~-2 ~ ~-1.5 {NoAI:1b,Silent:1b,DeathLootTable:"minecraft:empty",Tags:["flowered"],stew_effects:[{id:"minecraft:speed",duration:160},{id:"minecraft:jump_boost"}]}"#,
    "item replace entity @s weapon.mainhand with minecraft:oxeye_daisy 2",
];
const STEWED: &[&str] = &[
    "data get entity @e[tag=fed,limit=1] stew_effects",
    "item replace entity @s weapon.mainhand with minecraft:bowl 2",
];
const UNFLOWERED: &[&str] = &[
    "kill @e[tag=flowered]",
    "clear @s minecraft:suspicious_stew",
    "item replace entity @s weapon.mainhand with minecraft:mushroom_stew",
];

const SETUP: &[&str] = &["give @s minecraft:bucket 2", "give @s minecraft:wheat 4"];
const COWS: &[&str] = &[
    "summon cow ~3 ~ ~ {NoAI:1b,Silent:1b}",
    r#"summon cow ~3 ~ ~2 {NoAI:1b,Age:-24000,variant:"minecraft:cold",sound_variant:"minecraft:moody",Health:5f,ForcedAge:7}"#,
    r#"summon cow ~4 ~ ~-2 {NoAI:1b,variant:"minecraft:warm",sound_variant:"minecraft:moody",AgeLocked:1b,InLove:20}"#,
    r#"summon cow ~2 ~ ~-3 {NoAI:1b,variant:"minecraft:nosuch",Rotation:[45f,10f]}"#,
];
const CREATIVE: &[&str] = &[
    "gamemode creative",
    "clear @s minecraft:milk_bucket",
    "give @s minecraft:bucket",
];
const SURVIVAL: &[&str] = &["gamemode survival"];
const DANDELION: &[&str] =
    &["item replace entity @s weapon.mainhand with minecraft:golden_dandelion 2"];
const LOCKED: &[&str] = &[
    "execute if entity @e[type=minecraft:cow,nbt={AgeLocked:1b,PersistenceRequired:1b,Age:-24000}]",
];
const TEMPTED: &[&str] =
    &[r#"summon cow ~-6 ~ ~-3 {Silent:1b,Rotation:[-63f,0f],Tags:["tempted"]}"#];
const STILLED: &[&str] = &["data merge entity @e[tag=tempted,limit=1] {NoAI:1b}"];
const BURNING: &[&str] = &[
    "summon cow ~5 ~ ~4 {NoAI:1b,Silent:1b,Fire:20s,Health:1f}",
    r#"summon cow ~5 ~ ~-4 {NoAI:1b,Fire:20s,Health:1f,sound_variant:"minecraft:moody"}"#,
    "summon cow ~1 ~ ~5 {NoAI:1b,Silent:1b,Fire:20s,Health:1f,Age:-24000}",
];
const GROWING: &[&str] = &[
    "execute align xyz run fill ~-9 ~ ~6 ~-9 ~1 ~6 minecraft:stone",
    r#"execute align xyz run summon cow ~-7.75 ~ ~6.5 {NoAI:1b,Silent:1b,Age:-3,Tags:["grower"]}"#,
    "tick step 6",
    "data get entity @e[tag=grower,limit=1] Pos",
    "data get entity @e[tag=grower,limit=1] Age",
];
const SCALED: &[&str] = &[
    r#"execute align xyz run summon cow ~-12.5 ~ ~6.5 {NoAI:1b,Silent:1b,UUID:[I;9,77,1,1],Tags:["giant"],Passengers:[{id:"minecraft:chicken",NoAI:1b,Silent:1b,UUID:[I;9,77,1,2],Tags:["perched"]}]}"#,
    "attribute @e[tag=giant,limit=1] minecraft:scale base set 2",
    "attribute @e[tag=perched,limit=1] minecraft:scale base set 0.5",
    "tick step 3",
    "data get entity @e[tag=perched,limit=1] Pos",
    "execute at @e[tag=giant] positioned ~-0.5 ~2.5 ~-0.5 if entity @e[tag=giant,dx=0,dy=0,dz=0]",
    "execute at @e[tag=giant] positioned ~-0.5 ~3 ~-0.5 if entity @e[tag=giant,dx=0,dy=0,dz=0]",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), "cows", herd)
}

fn herd(party: &mut Party<'_>) {
    gather(party);
    commands(party, SETUP, SETTLE);
    let cows = commands(party, COWS, SETTLE);
    milk(party, &cows);
    let mooshrooms = commands(party, MOOSHROOMS, SETTLE);
    shear(party, &mooshrooms);
    flower(party);
    commands(party, BURNING, DYING);
    commands(party, &["give @s minecraft:wheat"], SETTLE);
    party.step_for(OPERATOR, "holds wheat", &[select(TEMPTING)], SETTLE);
    commands(party, TEMPTED, WALK);
    freeze(party);
    commands(party, STILLED, SETTLE);
    commands(party, &["give @s minecraft:wheat 4"], SETTLE);
    feed(party, &cows);
    commands(party, DANDELION, SETTLE);
    party.step_for(OPERATOR, "locks a calf's age", &[use_on(cows[1])], SETTLE);
    party.step_for(
        OPERATOR,
        "offers a golden dandelion to a cow",
        &[use_on(cows[0])],
        SETTLE,
    );
    commands(party, LOCKED, SETTLE);
    commands(party, GROWING, SETTLE);
    commands(party, SCALED, SETTLE);
}

fn shear(party: &mut Party<'_>, mooshrooms: &[i32]) {
    party.step_for(
        OPERATOR,
        "milks a mooshroom with one of two bowls",
        &[select(BOWLS), use_on(mooshrooms[0])],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "can't milk a mooshroom calf",
        &[use_on(mooshrooms[1])],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "can't shear a mooshroom calf",
        &[select(SHEARS), use_on(mooshrooms[1])],
        SETTLE,
    );
    party.mask_mob_heads(true);
    party.step_for(
        OPERATOR,
        "shears a brown mooshroom into a cow",
        &[use_on(mooshrooms[2])],
        SETTLE,
    );
    party.mask_mob_heads(false);
    party.step_for(
        OPERATOR,
        "milks a mooshroom with a bucket",
        &[select(MOOSHROOM_BUCKET), use_on(mooshrooms[0])],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "milks a mooshroom with the last bowl",
        &[select(BOWLS), use_on(mooshrooms[0])],
        SETTLE,
    );
}

fn flower(party: &mut Party<'_>) {
    let flowered = commands(party, FLOWERED, SETTLE);
    party.step_for(
        OPERATOR,
        "feeds a brown mooshroom a flower",
        &[use_on(flowered[0])],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "offers the fed mooshroom another flower",
        &[use_on(flowered[0])],
        SETTLE,
    );
    commands(party, STEWED, SETTLE);
    party.step_for(
        OPERATOR,
        "milks suspicious stew from the fed mooshroom",
        &[use_on(flowered[0])],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "milks a red mooshroom with saved stew effects",
        &[use_on(flowered[1])],
        SETTLE,
    );
    commands(party, UNFLOWERED, DYING);
}

fn milk(party: &mut Party<'_>, cows: &[i32]) {
    party.step_for(
        OPERATOR,
        "milks with one of two buckets",
        &[select(BUCKETS), use_on(cows[0])],
        SETTLE,
    );
    party.step_for(OPERATOR, "can't milk a calf", &[use_on(cows[1])], SETTLE);
    party.step_for(
        OPERATOR,
        "milks with the last bucket",
        &[use_on(cows[2])],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "milks with a milk bucket",
        &[use_on(cows[3])],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "touches a cow empty-handed",
        &[select(EMPTY), use_on(cows[0])],
        SETTLE,
    );
    commands(party, CREATIVE, SETTLE);
    party.step_for(
        OPERATOR,
        "milks in creative",
        &[select(BUCKETS), use_on(cows[0])],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "milks in creative with milk at hand",
        &[use_on(cows[2])],
        SETTLE,
    );
    commands(party, SURVIVAL, SETTLE);
}

fn feed(party: &mut Party<'_>, cows: &[i32]) {
    party.step_for(OPERATOR, "feeds a cow", &[use_on(cows[0])], SETTLE);
    party.step_for(OPERATOR, "feeds a calf", &[use_on(cows[1])], SETTLE);
    party.step_for(OPERATOR, "feeds a cow in love", &[use_on(cows[2])], SETTLE);
    party.step_for(
        OPERATOR,
        "feeds the loving cow again",
        &[use_on(cows[0])],
        SETTLE,
    );
}
