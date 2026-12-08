use std::net::SocketAddr;
use std::time::Duration;

use super::farm::{alone, commands, freeze};
use super::interaction::select;
use super::mobs::use_on;
use super::party::{Party, compare_parties};
use super::players::OPERATOR;

pub const GROUP: &str = "taming";
const SETTLE: Duration = Duration::from_millis(1000);
const TRIES: usize = 6;
const BONE: i16 = 0;
const SEEDS: i16 = 1;
const COD: i16 = 2;
const PUFFERFISH: i16 = 3;

const SETUP: &[&str] = &[
    "gamemode survival",
    "give @s minecraft:bone 16",
    "give @s minecraft:wheat_seeds 16",
    "give @s minecraft:cod 16",
    "give @s minecraft:pufferfish 16",
];
const STRAYS: &[&str] = &[
    "summon wolf ~3 ~ ~2 {NoAI:1b,UUID:[I;9,9,71,1],Tags:[\"wolf\"]}",
    "summon parrot ~3 ~ ~-2 {NoAI:1b,UUID:[I;9,9,71,2],Tags:[\"parrot\"]}",
    "summon cat ~-3 ~ ~2 {NoAI:1b,UUID:[I;9,9,71,3],Tags:[\"cat\"]}",
    "summon wolf ~-3 ~ ~-2 {NoAI:1b,UUID:[I;9,9,71,4],Age:-24000,Tags:[\"pup\"]}",
    "summon nautilus ~4 ~ ~ {NoAI:1b,UUID:[I;9,9,71,5],Tags:[\"nautilus\"]}",
    "summon zombie_nautilus ~-4 ~ ~ {NoAI:1b,UUID:[I;9,9,71,6],Tags:[\"undead\"]}",
];
const LOOKS: &[&str] = &[
    "data get entity @e[tag=wolf,limit=1] Owner",
    "data get entity @e[tag=wolf,limit=1] Sitting",
    "data get entity @e[tag=wolf,limit=1] Health",
    "data get entity @e[tag=parrot,limit=1] Owner",
    "data get entity @e[tag=parrot,limit=1] Sitting",
    "data get entity @e[tag=cat,limit=1] Owner",
    "data get entity @e[tag=cat,limit=1] Sitting",
    "data get entity @e[tag=pup,limit=1] Owner",
    "data get entity @e[tag=pup,limit=1] Age",
    "data get entity @e[tag=nautilus,limit=1] Owner",
    "data get entity @e[tag=undead,limit=1] Owner",
    "clear @s minecraft:pufferfish 0",
    "clear @s minecraft:bone 0",
    "clear @s minecraft:wheat_seeds 0",
    "clear @s minecraft:cod 0",
];
const SHY_CAT: &[&str] =
    &["summon ocelot ~ ~ ~6 {UUID:[I;9,9,71,7],PersistenceRequired:1b,Tags:[\"ocelot\"]}"];
const LURE: &[&str] = &["tick step 60"];
const OWN_PHASE: &str = "tick step 3";
const TRUST_LOOKS: &[&str] = &[
    "data get entity @e[tag=ocelot,limit=1] Trusting",
    "data get entity @e[tag=ocelot,limit=1] Pos",
];
const DONE: &[&str] = &["kill @e[type=!player]", "clear @s"];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), GROUP, tame)
}

fn tame(party: &mut Party<'_>) {
    alone(party);
    commands(party, SETUP, SETTLE);
    freeze(party);
    let strays: Vec<i32> = STRAYS
        .iter()
        .flat_map(|stray| commands(party, &[stray, OWN_PHASE], SETTLE))
        .collect();
    let feedings = [
        (BONE, strays[0], "a wolf"),
        (SEEDS, strays[1], "a parrot"),
        (COD, strays[2], "a cat"),
        (BONE, strays[3], "a wolf pup"),
        (PUFFERFISH, strays[4], "a nautilus"),
        (PUFFERFISH, strays[5], "a zombie nautilus"),
    ];
    for (food, stray, label) in feedings {
        party.step_for(
            OPERATOR,
            &format!("picks the food for {label}"),
            &[select(food)],
            SETTLE,
        );
        for _ in 0..TRIES {
            party.step_for(
                OPERATOR,
                &format!("feeds {label}"),
                &[use_on(stray)],
                SETTLE,
            );
        }
    }
    commands(party, LOOKS, SETTLE);
    let ocelot = commands(party, SHY_CAT, SETTLE);
    party.step_for(OPERATOR, "holds cod for an ocelot", &[select(COD)], SETTLE);
    commands(party, LURE, SETTLE);
    for _ in 0..TRIES {
        party.step_for(
            OPERATOR,
            "feeds a tempted ocelot",
            &[use_on(ocelot[0])],
            SETTLE,
        );
    }
    commands(party, TRUST_LOOKS, SETTLE);
    commands(party, DONE, SETTLE);
}
