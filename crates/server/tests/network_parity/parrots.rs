use std::net::SocketAddr;
use std::time::Duration;

use super::farm::{commands, freeze};
use super::interaction::select;
use super::mobs::use_on;
use super::party::{Party, compare_parties};
use super::players::{OPERATOR, uuid_array};

pub const PERCHER: &str = "Percher";
const SETTLE: Duration = Duration::from_millis(1500);
const DYING: Duration = Duration::from_millis(3500);
const COOKIE: i16 = 0;
const SEEDS: i16 = 1;
const EMPTY: i16 = 8;

const SETUP: &[&str] = &[
    "give @s minecraft:cookie",
    "give @s minecraft:wheat_seeds",
    "gamerule mob_drops false",
];

fn aviary() -> Vec<String> {
    let owner = uuid_array(OPERATOR);
    vec![
        format!("summon parrot ~2 ~ ~2 {{NoAI:1b,OnGround:1b,UUID:[I;9,9,5,1],Owner:{owner},Variant:1,Tags:[\"perched\"]}}"),
        format!("summon parrot ~2 ~ ~-2 {{NoAI:1b,OnGround:0b,UUID:[I;9,9,5,2],Owner:{owner},Variant:2,Tags:[\"flying\"]}}"),
        "summon parrot ~3 ~ ~ {NoAI:1b,OnGround:1b,UUID:[I;9,9,5,3],Owner:[I;1,2,3,4],Variant:3,Tags:[\"stranger\"]}".to_owned(),
        "summon parrot ~3 ~ ~3 {NoAI:1b,OnGround:1b,UUID:[I;9,9,5,4],Silent:1b,Variant:9,Tags:[\"doomed\"]}".to_owned(),
        format!("summon parrot ~3 ~ ~-3 {{NoAI:1b,OnGround:1b,UUID:[I;9,9,5,5],Silent:1b,Owner:{owner},Sitting:1b,Tags:[\"hit\"]}}"),
        "summon parrot ~4 ~ ~ {NoAI:1b,OnGround:1b,UUID:[I;9,9,5,6],Variant:4,Tags:[\"tame\"],Owner:[I;1,2,3,4]}".to_owned(),
        "summon marker ~ ~ ~ {UUID:[I;9,9,5,8],Tags:[\"impostor\"]}".to_owned(),
    ]
}

const BLOWS: &[&str] = &[
    "damage @e[tag=hit,limit=1] 1 minecraft:generic",
    "damage Percher 1 minecraft:generic",
];
const LOOKS: &[&str] = &[
    "data get entity @e[tag=perched,limit=1] Sitting",
    "data get entity @e[tag=flying,limit=1] Sitting",
    "data get entity @e[tag=stranger,limit=1] Sitting",
    "data get entity @e[tag=hit,limit=1] Sitting",
    "data get entity @e[tag=perched,limit=1] Variant",
    "data get entity @e[tag=doomed,limit=1] Variant",
    "data get entity @e[tag=tame,limit=1] Owner",
    "data get entity Percher ShoulderEntityLeft",
    "data get entity Percher ShoulderEntityRight",
    "data get entity @e[tag=shouldered,limit=1] Owner",
    "data get entity @e[tag=shouldered,limit=1] Pos",
    "data get entity @e[tag=shouldered,limit=1] Variant",
    "data get entity @e[tag=companion,limit=1] Pos",
    "kill @e[tag=impostor]",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), "parrots", aviary_scene)
}

fn aviary_scene(party: &mut Party<'_>) {
    party.join(OPERATOR);
    party.join(PERCHER);
    party.mask_player_heads(PERCHER);
    party.scatter_drops();
    commands(party, SETUP, SETTLE);
    freeze(party);
    let aviary = aviary();
    let aviary: Vec<&str> = aviary.iter().map(String::as_str).collect();
    let parrots = commands(party, &aviary, SETTLE);
    party.step_for(
        OPERATOR,
        "orders a perched parrot to sit",
        &[select(EMPTY), use_on(parrots[0])],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "taps a flying parrot",
        &[use_on(parrots[1])],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "taps a stranger's parrot",
        &[use_on(parrots[2])],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "offers seeds to a tame parrot",
        &[select(SEEDS), use_on(parrots[5])],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "feeds a parrot a cookie",
        &[select(COOKIE), use_on(parrots[3])],
        DYING,
    );
    commands(party, BLOWS, SETTLE);
    commands(party, LOOKS, SETTLE);
}
