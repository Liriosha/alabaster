use std::net::SocketAddr;
use std::time::Duration;

use super::farm::{alone, commands, freeze};
use super::interaction::select;
use super::mobs::use_on;
use super::party::{Party, compare_parties};
use super::players::OPERATOR;

const SETTLE: Duration = Duration::from_millis(1500);
const DYING: Duration = Duration::from_millis(3500);
const SEEDS: i16 = 0;

const SETUP: &[&str] = &["give @s minecraft:wheat_seeds 3"];
const BROOD: &[&str] = &[
    "summon chicken ~2 ~ ~ {NoAI:1b}",
    r#"summon chicken ~4 ~ ~2 {NoAI:1b,variant:"minecraft:warm",sound_variant:"minecraft:picky",EggLayTime:2}"#,
    r#"summon chicken ~4 ~ ~-2 {NoAI:1b,Age:-24000,variant:"minecraft:cold",EggLayTime:2}"#,
    r#"summon chicken ~3 ~ ~-4 {NoAI:1b,variant:"minecraft:cold",EggLayTime:3,Silent:1b}"#,
    "summon chicken ~5 ~ ~1 {NoAI:1b,IsChickenJockey:1b,EggLayTime:2}",
    "summon chicken ~5 ~ ~-1 {NoAI:1b,EggLayTime:2}",
];
const BURNING: &[&str] = &[
    "summon chicken ~6 ~ ~4 {NoAI:1b,Silent:1b,Fire:20s,Health:1f}",
    r#"summon chicken ~6 ~ ~-4 {NoAI:1b,Fire:20s,Health:1f,sound_variant:"minecraft:picky",Age:-24000}"#,
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), "chickens", roost)
}

fn roost(party: &mut Party<'_>) {
    alone(party);
    commands(party, SETUP, SETTLE);
    let brood = commands(party, BROOD, SETTLE);
    commands(party, BURNING, DYING);
    freeze(party);
    party.step_for(
        OPERATOR,
        "feeds a hen",
        &[select(SEEDS), use_on(brood[0])],
        SETTLE,
    );
    party.step_for(OPERATOR, "feeds a chick", &[use_on(brood[2])], SETTLE);
    party.step_for(
        OPERATOR,
        "feeds the hen in love",
        &[use_on(brood[0])],
        SETTLE,
    );
}
