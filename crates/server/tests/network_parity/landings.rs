use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play;

use super::commands::{step_ticks_at_once, step_ticks_on_sync, synced_command};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scattered_scenarios;

const DROPPED: &str = r#"tellraw @s {"nbt":"Pos","entity":"@e[tag=drop]"}"#;
const SET: Duration = Duration::from_millis(300);
const FALL_TICKS: u64 = 60;
const CHOKE_TICKS: u64 = 60;
const POOF_TICKS: u64 = 30;

const GROUNDS: &[&str] = &[
    "gamerule random_tick_speed 0",
    "give @s minecraft:carrot",
    "fill ~-8 ~-1 ~-8 ~8 ~-1 ~8 minecraft:stone",
    "setblock ~-3 ~-1 ~3 minecraft:hay_block",
    "setblock ~3 ~-1 ~-3 minecraft:white_wool",
];
const DROPS: &[&str] = &[
    r#"summon pig ~3 ~8 ~3 {Silent:1b,Tags:["drop"],DeathLootTable:"minecraft:empty"}"#,
    r#"summon pig ~-3 ~8 ~3 {Silent:1b,Tags:["drop"],DeathLootTable:"minecraft:empty"}"#,
    r#"summon pig ~3 ~8 ~-3 {Silent:1b,Health:5f,Tags:["drop"],DeathLootTable:"minecraft:empty"}"#,
    r#"summon pig ~-3 ~4 ~-3 {Silent:1b,Tags:["drop"],DeathLootTable:"minecraft:empty"}"#,
];
const WALLS: &[&str] = &[
    "setblock ~-6 ~ ~-6 minecraft:stone",
    r#"summon pig ~-6 ~ ~-6 {NoAI:1b,Silent:1b,Health:3f,DeathLootTable:"minecraft:empty"}"#,
    "setblock ~-7 ~ ~-7 minecraft:glass",
    r#"summon pig ~-7 ~ ~-7 {NoAI:1b,Silent:1b,Health:3f,Tags:["glass"],DeathLootTable:"minecraft:empty"}"#,
    "fill ~7 ~ ~-1 ~7 ~1 ~-1 minecraft:dirt",
    r#"summon zombie ~7 ~ ~-1 {NoAI:1b,Silent:1b,Health:2f,DeathLootTable:"minecraft:empty",PersistenceRequired:1b}"#,
];

const BURIED: &[&str] = &[
    "gamemode survival",
    "setblock ~ ~1 ~ minecraft:stone",
    "setblock ~ ~1 ~ minecraft:air",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scattered_scenarios(
        (vanilla, None),
        (ours, None),
        "landings",
        &[(OPERATOR, land)],
    )
}

fn land(session: &mut Session) {
    run(session, GROUNDS, SET);
    run(session, &["tick freeze"], SET);
    let sync = synced_run(session, DROPS);
    step_ticks_on_sync(session, sync + 1, FALL_TICKS);
    run(session, &[DROPPED], SET);
    run(session, &["kill @e[tag=drop]"], SET);
    step_ticks_at_once(session, POOF_TICKS);
    let sync = synced_run(session, WALLS);
    step_ticks_on_sync(session, sync + 1, CHOKE_TICKS);
    run(session, &["kill @e[tag=glass]"], SET);
    step_ticks_at_once(session, POOF_TICKS);
    run(session, &["tick unfreeze"], SET);
    run(session, BURIED, SET + SET);
}

fn synced_run(session: &mut Session, commands: &[&str]) -> u64 {
    commands
        .iter()
        .fold(0, |_, command| synced_command(session, command, SET))
}

fn run(session: &mut Session, commands: &[&str], wait: Duration) {
    for command in commands {
        session.step(&format!("/{command}"), &[play::chat_command(command)], wait);
    }
}
