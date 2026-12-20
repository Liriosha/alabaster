use std::net::SocketAddr;

use super::commands::{run, suggest};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

const FILL_BIOME_COMMANDS: &[&str] = &[
    "execute positioned 40.5 -60 40.5 run fillbiome ~ ~ ~ ~ ~ ~ minecraft:desert",
    "execute positioned 40.5 -60 40.5 run fillbiome ~ ~ ~ ~ ~ ~ desert",
    "execute positioned 40.5 -60 40.5 run fillbiome ~-8 ~-8 ~-8 ~8 ~8 ~8 badlands",
    "execute positioned 40.5 -60 40.5 run fillbiome ~3 ~-2 ~5 ~-6 ~7 ~-1 cherry_grove",
    "fillbiome 32 -64 32 47 319 47 minecraft:badlands",
    "gamerule max_block_modifications 100000",
    "fillbiome 32 -64 32 47 319 47 minecraft:badlands",
    "execute positioned 40.5 -60 40.5 run fillbiome ~ ~ ~ ~ ~ ~ nope",
    "execute positioned 40.5 -60 40.5 run fillbiome ~-4 ~ ~-4 ~4 ~4 ~4 plains replace badlands",
    "execute positioned 40.5 -60 40.5 run fillbiome ~-4 ~ ~-4 ~4 ~4 ~4 jungle replace #minecraft:is_badlands",
    "execute positioned 40.5 -60 40.5 run fillbiome ~-4 ~ ~-4 ~4 ~4 ~4 jungle replace #minecraft:is_ocean",
    "execute positioned 40.5 -60 40.5 run fillbiome ~ ~ ~ ~ ~ ~ plains replace #minecraft:nope",
    "execute positioned 40.5 -60 40.5 run fillbiome ~ ~ ~ ~ ~ ~ plains replace #",
    "execute positioned 40.5 -60 40.5 run fillbiome ~ ~ ~ ~ ~ ~ plains replace nope",
    "fillbiome 1000 0 1000 1001 1 1001 plains",
    "execute positioned 40.5 -60 40.5 run fillbiome ~ 400 ~ ~ 400 ~ plains",
    "execute positioned 40.5 -60 40.5 run fillbiome ~ ~ ~ ~ ~ ~ the_void",
    "execute in minecraft:the_nether run fillbiome 0 0 0 1 1 1 plains",
    "execute positioned 40.5 -60 40.5 run fillbiome ~ ~ ~ ~ ~ ~ plains extra",
];
const FILL_BIOME_SUGGESTIONS: &[&str] = &[
    "/fillbiome ~ ~ ~ ~ ~ ~ ",
    "/fillbiome ~ ~ ~ ~ ~ ~ des",
    "/fillbiome ~ ~ ~ ~ ~ ~ plains ",
    "/fillbiome ~ ~ ~ ~ ~ ~ plains replace ",
    "/fillbiome ~ ~ ~ ~ ~ ~ plains replace #minecraft:is_",
    "/fillbiome ~ ~ ~ ~ ~ ~ plains replace #",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "fillbiome",
        &[(OPERATOR, fill)],
    )
}

fn fill(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    run(session, FILL_BIOME_COMMANDS);
    suggest(session, FILL_BIOME_SUGGESTIONS);
}
