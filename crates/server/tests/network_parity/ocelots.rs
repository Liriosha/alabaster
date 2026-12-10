use std::net::SocketAddr;
use std::time::Duration;

use super::farm::{alone, commands, freeze};
use super::interaction::select;
use super::mobs::use_on;
use super::party::{Party, compare_parties};
use super::players::OPERATOR;

const SETTLE: Duration = Duration::from_millis(1500);
const DYING: Duration = Duration::from_millis(3500);
const SALMON: i16 = 0;
const EMPTY: i16 = 8;

const SETUP: &[&str] = &["give @s minecraft:salmon 4"];
const JUNGLE: &[&str] = &[
    "summon ocelot ~2 ~ ~2 {NoAI:1b,UUID:[I;9,9,6,1],Tags:[\"wild\"]}",
    "summon ocelot ~2 ~ ~-2 {NoAI:1b,UUID:[I;9,9,6,2],Trusting:1b,Tags:[\"trusting\"]}",
    "summon ocelot ~3 ~ ~ {NoAI:1b,UUID:[I;9,9,6,3],Age:-24000,Tags:[\"cub\"]}",
    "summon ocelot ~4 ~ ~-2 {NoAI:1b,UUID:[I;9,9,6,5],Silent:1b,Tags:[\"hit\"]}",
    "summon ocelot ~3 ~ ~3 {NoAI:1b,UUID:[I;9,9,6,4],Silent:1b,Tags:[\"doomed\"]}",
];
const BLOWS: &[&str] = &["damage @e[tag=hit,limit=1] 1 minecraft:generic"];
const KILLS: &[&str] = &["kill @e[tag=doomed,limit=1]"];
const LOOKS: &[&str] = &[
    "data get entity @e[tag=wild,limit=1] InLove",
    "data get entity @e[tag=wild,limit=1] Trusting",
    "data get entity @e[tag=trusting,limit=1] Trusting",
    "data get entity @e[tag=trusting,limit=1] InLove",
    "data get entity @e[tag=cub,limit=1] Age",
    "data get entity @e[tag=hit,limit=1] Health",
    "data get entity @e[tag=wild,limit=1] PersistenceRequired",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), "ocelots", jungle)
}

fn jungle(party: &mut Party<'_>) {
    alone(party);
    commands(party, SETUP, SETTLE);
    freeze(party);
    let ocelots = commands(party, JUNGLE, SETTLE);
    party.step_for(
        OPERATOR,
        "feeds a wild ocelot",
        &[select(SALMON), use_on(ocelots[0])],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "feeds a trusting ocelot",
        &[use_on(ocelots[1])],
        SETTLE,
    );
    party.step_for(OPERATOR, "feeds a cub", &[use_on(ocelots[2])], SETTLE);
    party.step_for(
        OPERATOR,
        "taps an ocelot",
        &[select(EMPTY), use_on(ocelots[0])],
        SETTLE,
    );
    commands(party, BLOWS, SETTLE);
    commands(party, KILLS, DYING);
    commands(party, LOOKS, SETTLE);
}
