use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play;

use super::commands::{resave_chunks, wait_out_chunk_saves};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

const SETTLE: Duration = Duration::from_millis(1500);
const RESAVED: &[&str] = &[
    "~-2 ~10 ~2",
    "~2 ~10 ~",
    "~2 ~10 ~2",
    "~ ~10 ~",
    "~-3 ~10 ~-3",
    "~3 ~10 ~-3",
    "~7 ~10 ~",
    "~7 ~10 ~2",
    "~7 ~10 ~-2",
];

const FALLS: &[&str] = &[
    "gamerule random_tick_speed 0",
    r#"summon falling_block ~2 ~4 ~ {BlockState:"minecraft:sand"}"#,
    r#"summon falling_block ~2 ~4 ~ {BlockState:{id:"minecraft:red_sand"}}"#,
    "setblock ~-2 ~ ~2 minecraft:short_grass",
    r#"summon falling_block ~-2 ~3 ~2 {BlockState:"minecraft:gravel"}"#,
    r#"summon falling_block ~2 ~3 ~2 {BlockState:{id:"minecraft:oak_stairs",properties:{facing:"east",half:"top",shape:"nonsense"}}}"#,
    "setblock ~ ~ ~ minecraft:oak_slab",
    r#"summon falling_block ~ ~3 ~ {BlockState:"minecraft:stone",CancelDrop:1b}"#,
    r#"summon falling_block ~ ~3 ~ {BlockState:"minecraft:stone",DropItem:0b}"#,
    "gamerule entity_drops false",
    r#"summon falling_block ~ ~3 ~ {BlockState:"minecraft:dirt"}"#,
    "gamerule entity_drops true",
    "setblock ~ ~ ~ minecraft:air",
    r#"summon falling_block ~ ~2 ~ {BlockState:"minecraft:air"}"#,
    r#"summon falling_block ~ ~1 ~ {BlockState:"minecraft:cobblestone",Time:600,NoGravity:1b,DropItem:0b}"#,
    r#"summon falling_block ~-3 ~4 ~-3 {BlockState:{id:"minecraft:anvil",properties:{facing:"west"}},NoGravity:1b,Time:-100000}"#,
    r#"summon falling_block ~3 ~4 ~-3 {BlockState:"minecraft:nonsense",NoGravity:1b,Time:-100000}"#,
    "setblock ~5 ~-1 ~ minecraft:water",
    "setblock ~5 ~ ~ minecraft:frogspawn strict",
    r#"summon falling_block ~5 ~3 ~ {BlockState:"minecraft:sand"}"#,
    "setblock ~7 ~ ~ minecraft:oak_leaves[persistent=true]",
    r#"summon falling_block ~7 ~3 ~ {BlockState:"minecraft:torch"}"#,
    r#"summon falling_block ~7 ~3 ~2 {BlockState:"minecraft:cactus"}"#,
    "setblock ~7 ~-1 ~-2 minecraft:sand",
    r#"summon falling_block ~7 ~3 ~-2 {BlockState:"minecraft:cactus"}"#,
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "falling",
        &[(OPERATOR, fall)],
    )
}

fn fall(session: &mut Session) {
    wait_out_chunk_saves(session);
    for command in FALLS {
        session.step(
            &format!("/{command}"),
            &[play::chat_command(command)],
            SETTLE,
        );
    }
    resave_chunks(session, RESAVED);
}
