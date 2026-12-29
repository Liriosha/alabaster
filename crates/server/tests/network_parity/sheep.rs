use std::net::SocketAddr;
use std::time::Duration;

use super::farm::{alone, commands, freeze};
use super::interaction::select;
use super::mobs::use_on;
use super::party::{Party, compare_parties};
use super::players::OPERATOR;

const SETTLE: Duration = Duration::from_millis(1500);
const DYING: Duration = Duration::from_millis(3500);
const SHEARS: i16 = 0;
const DYE: i16 = 1;
const WHEAT: i16 = 2;

const SETUP: &[&str] = &[
    "give @s minecraft:shears",
    "give @s minecraft:red_dye 2",
    "give @s minecraft:wheat 2",
];
const FLOCK: &[&str] = &[
    "summon sheep ~4 ~ ~ {NoAI:1b}",
    "summon sheep ~2 ~ ~2 {NoAI:1b,Color:14b,Silent:1b}",
    "summon sheep ~3 ~ ~-2 {NoAI:1b,Sheared:1b,Color:4b}",
    "summon sheep ~1 ~ ~-3 {NoAI:1b,Age:-24000,Color:15b}",
    "summon sheep ~4 ~ ~1 {NoAI:1b,Color:99b}",
];
const BURNING: &[&str] = &[
    "summon sheep ~5 ~ ~4 {NoAI:1b,Silent:1b,Fire:20s,Health:1f,Color:11b}",
    "summon sheep ~5 ~ ~-4 {NoAI:1b,Silent:1b,Fire:20s,Health:1f,Sheared:1b}",
    "summon sheep ~1 ~ ~5 {NoAI:1b,Fire:20s,Health:1f}",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), "sheep", graze)
}

fn graze(party: &mut Party<'_>) {
    alone(party);
    commands(party, SETUP, SETTLE);
    let flock = commands(party, FLOCK, SETTLE);
    party.step_for(
        OPERATOR,
        "shears a white sheep",
        &[select(SHEARS), use_on(flock[0])],
        SETTLE,
    );
    party.step_for(OPERATOR, "shears it again", &[use_on(flock[0])], SETTLE);
    party.step_for(OPERATOR, "can't shear a lamb", &[use_on(flock[3])], SETTLE);
    party.step_for(
        OPERATOR,
        "can't dye a sheared sheep",
        &[select(DYE), use_on(flock[2])],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "can't dye a red sheep red",
        &[use_on(flock[1])],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "dyes a black lamb red",
        &[use_on(flock[3])],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "dyes a sheep of a bad color",
        &[use_on(flock[4])],
        SETTLE,
    );
    commands(party, BURNING, DYING);
    freeze(party);
    party.step_for(
        OPERATOR,
        "feeds a sheep",
        &[select(WHEAT), use_on(flock[1])],
        SETTLE,
    );
    party.step_for(OPERATOR, "feeds a lamb", &[use_on(flock[3])], SETTLE);
}
