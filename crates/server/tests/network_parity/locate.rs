use std::net::SocketAddr;

use calcite_protocol::play;

use super::commands::{run, suggest};
use super::debug_values::{step_with_sorted_values, subscription};
use super::explorer_maps;
use super::join::Session;
use super::pair::Pair;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

pub const GROUP: &str = "locate";
const DEBUG_STRUCTURES: &str = "minecraft:structures";
const BESIDE_THE_MINESHAFT: &[&str] = &["setblock 120 199 -56 stone", "tp @s 120.5 200 -55.5"];

const STRUCTURES: &[&str] = &[
    "locate structure minecraft:village_plains",
    "locate structure #minecraft:village",
    "locate structure mineshaft",
    "locate structure #minecraft:on_ocean_explorer_maps",
    "locate structure #minecraft:eye_of_ender_located",
    "locate structure minecraft:fortress",
    "execute in minecraft:the_nether run locate structure fortress",
    "execute in minecraft:the_nether run locate structure #minecraft:ruined_portal",
    "locate structure nope",
    "locate structure #minecraft:nope",
    "locate structure Bad",
    "locate structure #",
    "locate structure",
];
const BIOMES: &[&str] = &[
    "locate biome minecraft:plains",
    "locate biome #minecraft:is_overworld",
    "locate biome #minecraft:is_ocean",
    "locate biome minecraft:the_void",
    "execute in minecraft:the_nether run locate biome #minecraft:is_nether",
    "execute in minecraft:the_end run locate biome minecraft:the_end",
    "locate biome nope",
    "locate biome #minecraft:nope",
];
const POIS: &[&str] = &[
    "setblock ~3 ~ ~ bell",
    "setblock ~-5 ~ ~2 composter",
    "setblock ~ ~ ~7 lodestone",
    "locate poi minecraft:meeting",
    "locate poi #minecraft:acquirable_job_site",
    "locate poi lodestone",
    "locate poi minecraft:nether_portal",
    "locate poi #minecraft:bee_home",
    "locate poi nope",
];
const SUGGESTIONS: &[&str] = &[
    "/locate ",
    "/locate structure ",
    "/locate structure #",
    "/locate structure minecraft:vil",
    "/locate structure #minecraft:v",
    "/locate biome #",
    "/locate biome min",
    "/locate poi ",
    "/locate poi #",
];

pub fn set_up(pair: &mut Pair) {
    explorer_maps::set_up(pair);
}

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios((vanilla, None), (ours, None), GROUP, &[(OPERATOR, locate)])
}

fn locate(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    run(session, STRUCTURES);
    run(session, BIOMES);
    run(session, POIS);
    suggest(session, SUGGESTIONS);
    run(session, BESIDE_THE_MINESHAFT);
    step_with_sorted_values(
        session,
        "subscribes to structures",
        &[play::debug_subscription_request(&[subscription(
            DEBUG_STRUCTURES,
        )])],
    );
}
