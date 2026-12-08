use std::net::SocketAddr;

use super::commands;
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scattered_scenarios;
use super::waits::STEP;

const FALL_TICKS: u64 = 30;

const SETUP: &[&str] = &[
    "gamerule random_tick_speed 0",
    "tp @s 0.5 -60 6.5 180 0",
    "tick freeze",
    "fill -2 -61 -2 6 -61 2 minecraft:water",
    "setblock 2 -60 4 minecraft:sculk_sensor",
];

const FALLERS: &[&str] = &[
    r#"summon minecraft:item 0.5 -57 0.5 {Item:{id:"minecraft:apple",count:1}}"#,
    "summon minecraft:pig 4.5 -57 0.5 {NoAI:1b}",
];

const READ: &[&str] = &[
    r#"tellraw @s {"nbt":"Pos","entity":"@e[type=item,limit=1]"}"#,
    r#"tellraw @s {"nbt":"Pos","entity":"@e[type=pig,limit=1]"}"#,
    "kill @e[type=!player]",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scattered_scenarios(
        (vanilla, None),
        (ours, None),
        "splashes",
        &[(OPERATOR, splashes)],
    )
}

fn splashes(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    commands::run(session, SETUP);
    let sync = FALLERS.iter().fold(0, |_, command| {
        commands::synced_command(session, command, STEP)
    });
    commands::step_ticks_on_sync(session, sync + 1, FALL_TICKS);
    commands::run(session, READ);
}
