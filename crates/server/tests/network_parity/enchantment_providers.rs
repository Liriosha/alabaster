use std::net::SocketAddr;
use std::time::Duration;

use super::commands::run;
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

pub const GROUP: &str = "enchantment-providers";

const SETTLING: Duration = Duration::from_secs(2);
const SETUP: &[&str] = &[
    "gamemode creative",
    "tp @s 40.5 -60 40.5",
    "summon enderman 46.5 -60 46.5 {NoAI:1b,Silent:1b,DeathLootTable:\"minecraft:empty\",carriedBlockState:{id:\"minecraft:grass_block\"}}",
    "kill @e[type=enderman]",
];
const CHECKS: &[&str] = &[
    "execute if entity @e[type=item,nbt={Item:{id:\"minecraft:dirt\"}}]",
    "execute if entity @e[type=item,nbt={Item:{id:\"minecraft:grass_block\"}}]",
    "kill @e[type=item]",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        GROUP,
        &[(OPERATOR, drop_block)],
    )
}

fn drop_block(session: &mut Session) {
    session.transcript.scattered_drops = true;
    run(session, SETUP);
    session.listen("the enderman dies and drops its block", SETTLING);
    run(session, CHECKS);
}
