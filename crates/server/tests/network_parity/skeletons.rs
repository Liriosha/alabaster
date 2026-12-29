use std::net::SocketAddr;
use std::time::Duration;

use super::farm::{alone, commands};
use super::interaction::select;
use super::mobs::use_on;
use super::party::{Party, compare_parties};
use super::players::OPERATOR;

const SETTLE: Duration = Duration::from_millis(1500);
const DYING: Duration = Duration::from_millis(3500);
const CONVERTING: Duration = Duration::from_millis(4000);
const SHEARS: i16 = 0;
const SETUP: &[&str] = &[
    "difficulty normal",
    "gamerule advance_time false",
    "time set midnight",
    "gamerule mob_drops false",
    "gamemode survival",
    "clear @s",
    "give @s minecraft:shears",
];
const SAVED: &[&str] = &[
    "summon skeleton ~3 ~ ~ {NoAI:1b,Silent:1b,Rotation:[90f,0f]}",
    r#"summon skeleton ~3 ~ ~2 {NoAI:1b,Silent:1b,equipment:{mainhand:{id:"minecraft:bow"}},StrayConversionTime:-1}"#,
    r#"summon stray ~3 ~ ~4 {NoAI:1b,Silent:1b,equipment:{mainhand:{id:"minecraft:bow"},head:{id:"minecraft:leather_helmet"}},CustomName:"Frosty"}"#,
    "summon bogged ~5 ~ ~ {NoAI:1b,Silent:1b,sheared:1b}",
    r#"summon parched ~5 ~ ~2 {NoAI:1b,Silent:1b,equipment:{mainhand:{id:"minecraft:bow"}}}"#,
    r#"summon wither_skeleton ~5 ~ ~4 {NoAI:1b,Silent:1b,equipment:{mainhand:{id:"minecraft:stone_sword"}},Rotation:[45f,0f]}"#,
];
const AFFECTED: &[&str] = &[
    "effect give @e[type=wither_skeleton] minecraft:wither 10",
    "effect give @e[type=parched] minecraft:weakness 10",
    "effect give @e[type=bogged] minecraft:poison 10",
    "effect give @e[type=stray] minecraft:slowness 10",
];
const FROZEN: &[&str] = &[
    r#"summon skeleton ~7 ~ ~ {NoAI:1b,Silent:1b,equipment:{mainhand:{id:"minecraft:bow"}},StrayConversionTime:20}"#,
];
const SHORN: &[&str] = &["summon bogged ~4 ~ ~ {NoAI:1b,Silent:1b,Rotation:[90f,0f]}"];
const CLEANUP: &[&str] = &[
    "kill @e[type=skeleton]",
    "kill @e[type=stray]",
    "kill @e[type=bogged]",
    "kill @e[type=parched]",
    "kill @e[type=wither_skeleton]",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), "skeletons", rattle)
}

fn rattle(party: &mut Party<'_>) {
    alone(party);
    party.mask_mob_heads(true);
    commands(party, SETUP, SETTLE);
    commands(party, SAVED, SETTLE);
    commands(party, AFFECTED, SETTLE);
    commands(party, CLEANUP, DYING);
    commands(party, FROZEN, CONVERTING);
    let bogged = commands(party, SHORN, SETTLE);
    party.step_for(OPERATOR, "takes the shears", &[select(SHEARS)], SETTLE);
    party.step_for(OPERATOR, "shears a bogged", &[use_on(bogged[0])], SETTLE);
    party.step_for(
        OPERATOR,
        "shears the shorn bogged",
        &[use_on(bogged[0])],
        SETTLE,
    );
    commands(party, CLEANUP, DYING);
}
