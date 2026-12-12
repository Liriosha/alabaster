use std::net::SocketAddr;
use std::time::Duration;

use super::farm::{alone, commands, freeze};
use super::interaction::select;
use super::mobs::use_on;
use super::party::{Party, compare_parties};
use super::players::{OPERATOR, uuid_array};

const SETTLE: Duration = Duration::from_millis(1500);
const DYING: Duration = Duration::from_millis(3500);
const COD: i16 = 0;
const BLUE_DYE: i16 = 1;
const RED_DYE: i16 = 2;
const EMPTY: i16 = 8;

const SETUP: &[&str] = &[
    "give @s minecraft:cod 8",
    "give @s minecraft:blue_dye 2",
    "give @s minecraft:red_dye",
];

fn litter() -> Vec<String> {
    let owner = uuid_array(OPERATOR);
    vec![
        format!("summon cat ~2 ~ ~2 {{NoAI:1b,UUID:[I;9,9,7,1],Owner:{owner},Health:4f,Tags:[\"fed\"],variant:\"minecraft:calico\",sound_variant:\"minecraft:royal\"}}"),
        format!("summon cat ~2 ~ ~-2 {{NoAI:1b,UUID:[I;9,9,7,2],Owner:{owner},Tags:[\"dyed\"],CollarColor:3b}}"),
        format!("summon cat ~3 ~ ~ {{NoAI:1b,UUID:[I;9,9,7,3],Silent:1b,Owner:{owner},Tags:[\"sitter\"],variant:\"minecraft:jellie\"}}"),
        "summon cat ~3 ~ ~3 {NoAI:1b,UUID:[I;9,9,7,4],Owner:[I;1,2,3,4],Tags:[\"stranger\"],variant:\"minecraft:persian\"}".to_owned(),
        "summon cat ~3 ~ ~-3 {NoAI:1b,UUID:[I;9,9,7,5],Silent:1b,Tags:[\"stray\"]}".to_owned(),
        format!("summon cat ~4 ~ ~2 {{NoAI:1b,UUID:[I;9,9,7,6],Owner:{owner},Age:-24000,Tags:[\"kitten\"],variant:\"minecraft:siamese\"}}"),
        format!("summon cat ~4 ~ ~-2 {{NoAI:1b,UUID:[I;9,9,7,7],Silent:1b,Owner:{owner},Tags:[\"doomed\"],CustomName:\"Tom\",CollarColor:44b}}"),
    ]
}

const BLOWS: &[&str] = &[
    "damage @e[tag=sitter,limit=1] 1 minecraft:generic",
    "damage @e[tag=stray,limit=1] 2 minecraft:generic",
];
const KILLS: &[&str] = &["kill @e[tag=doomed,limit=1]"];
const LOOKS: &[&str] = &[
    "data get entity @e[tag=fed,limit=1] Health",
    "data get entity @e[tag=sitter,limit=1] Health",
    "data get entity @e[tag=stray,limit=1] Health",
    "data get entity @e[tag=fed,limit=1] CollarColor",
    "data get entity @e[tag=dyed,limit=1] CollarColor",
    "data get entity @e[tag=dyed,limit=1] Sitting",
    "data get entity @e[tag=sitter,limit=1] Sitting",
    "data get entity @e[tag=stranger,limit=1] InLove",
    "data get entity @e[tag=stranger,limit=1] PersistenceRequired",
    "data get entity @e[tag=stray,limit=1] PersistenceRequired",
    "data get entity @e[tag=stray,limit=1] variant",
    "data get entity @e[tag=stray,limit=1] sound_variant",
    "data get entity @e[tag=kitten,limit=1] Age",
    "data get entity @e[tag=fed,limit=1] sound_variant",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), "cats", den)
}

fn den(party: &mut Party<'_>) {
    alone(party);
    commands(party, SETUP, SETTLE);
    let litter = litter();
    let litter: Vec<&str> = litter.iter().map(String::as_str).collect();
    freeze(party);
    let cats = commands(party, &litter, SETTLE);
    party.step_for(
        OPERATOR,
        "feeds a hurt cat",
        &[select(COD), use_on(cats[0])],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "feeds a stranger's cat",
        &[use_on(cats[3])],
        SETTLE,
    );
    party.step_for(OPERATOR, "feeds a kitten", &[use_on(cats[5])], SETTLE);
    party.step_for(
        OPERATOR,
        "dyes a collar blue",
        &[select(BLUE_DYE), use_on(cats[1])],
        SETTLE,
    );
    party.step_for(OPERATOR, "dyes it blue again", &[use_on(cats[1])], SETTLE);
    party.step_for(
        OPERATOR,
        "dyes another collar red",
        &[select(RED_DYE), use_on(cats[0])],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "orders a cat to sit",
        &[select(EMPTY), use_on(cats[2])],
        SETTLE,
    );
    party.step_for(OPERATOR, "taps a stray", &[use_on(cats[4])], SETTLE);
    party.step_for(
        OPERATOR,
        "taps a stranger's cat",
        &[use_on(cats[3])],
        SETTLE,
    );
    commands(party, BLOWS, SETTLE);
    commands(party, KILLS, DYING);
    commands(party, LOOKS, SETTLE);
}
