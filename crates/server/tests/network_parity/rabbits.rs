use std::net::SocketAddr;
use std::time::Duration;

use super::farm::{alone, commands, freeze};
use super::interaction::select;
use super::mobs::use_on;
use super::party::{Party, compare_parties};
use super::players::OPERATOR;

const SETTLE: Duration = Duration::from_millis(1500);
const HOP: Duration = Duration::from_millis(5000);
const DYING: Duration = Duration::from_millis(3500);
const CARROTS: i16 = 0;

const SETUP: &[&str] = &["give @s minecraft:carrot 4"];
const WARREN: &[&str] = &[
    "summon rabbit ~2 ~ ~ {NoAI:1b}",
    "summon rabbit ~3 ~ ~2 {NoAI:1b,RabbitType:1,Age:-24000}",
    "summon rabbit ~3 ~ ~-2 {NoAI:1b,RabbitType:99}",
    r#"summon rabbit ~4 ~ ~3 {NoAI:1b,RabbitType:99,CustomName:"Toast"}"#,
    "summon rabbit ~4 ~ ~-3 {NoAI:1b,RabbitType:7,MoreCarrotTicks:30,Silent:1b}",
    "summon rabbit ~5 ~ ~ {NoAI:1b,RabbitType:5,InLove:30,Health:2f}",
];
const BURNING: &[&str] = &[
    "summon rabbit ~6 ~ ~4 {NoAI:1b,Silent:1b,Fire:20s,Health:1f,RabbitType:4}",
    "summon rabbit ~6 ~ ~-4 {NoAI:1b,Fire:20s,Health:1f,RabbitType:99}",
    "summon rabbit ~1 ~ ~5 {NoAI:1b,Silent:1b,Fire:20s,Health:1f,Age:-24000}",
];
const CREATIVE: &[&str] = &["gamemode creative"];
const SURVIVAL: &[&str] = &["gamemode survival"];
const TEMPTED: &[&str] = &["summon rabbit ~-6 ~ ~-3 {Silent:1b,RabbitType:2,Rotation:[-63f,0f]}"];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), "rabbits", warren)
}

fn warren(party: &mut Party<'_>) {
    alone(party);
    commands(party, SETUP, SETTLE);
    let rabbits = commands(party, WARREN, SETTLE);
    commands(party, BURNING, DYING);
    commands(party, CREATIVE, SETTLE);
    party.step_for(OPERATOR, "holds carrots", &[select(CARROTS)], SETTLE);
    commands(party, TEMPTED, HOP);
    freeze(party);
    commands(party, SURVIVAL, SETTLE);
    party.step_for(OPERATOR, "feeds a rabbit", &[use_on(rabbits[0])], SETTLE);
    party.step_for(OPERATOR, "feeds a kit", &[use_on(rabbits[1])], SETTLE);
    party.step_for(
        OPERATOR,
        "feeds the rabbit in love",
        &[use_on(rabbits[0])],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "feeds the killer bunny",
        &[use_on(rabbits[2])],
        SETTLE,
    );
}
