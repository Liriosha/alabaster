use std::net::SocketAddr;

use super::commands;
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scattered_scenarios;
use super::waits::STEP;

const FLOAT_TICKS: u64 = 10;

const SETUP: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule mob_drops false",
    "tp @s 0.5 -60 14.5 180 0",
    "fill 9 -62 9 13 -61 13 minecraft:water",
    "tick freeze",
];
const BOAT: &str = r#"summon minecraft:oak_boat 11.5 -61.4 11.5 {Silent:1b,Rotation:[0f,0f],UUID:[I;6,6,6,1],Passengers:[{id:"minecraft:pig",NoAI:1b,Silent:1b,Fire:200s,Rotation:[0f,0f],UUID:[I;6,6,6,2],Tags:["rider"]}]}"#;
const SWIMMER: &str = r#"summon minecraft:pig 10.5 -61.4 9.5 {NoAI:1b,Silent:1b,Fire:200s,Rotation:[0f,0f],UUID:[I;6,6,6,3],Tags:["swimmer"]}"#;

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scattered_scenarios(
        (vanilla, None),
        (ours, None),
        "boat_passengers",
        &[(OPERATOR, passengers)],
    )
}

fn run(session: &mut Session, command: &str) {
    commands::run(session, &[command]);
}

fn passengers(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    for command in SETUP {
        run(session, command);
    }
    commands::synced_command(session, BOAT, STEP);
    commands::synced_command(session, SWIMMER, STEP);
    commands::step_ticks_on_sync(session, session.transcript.time_syncs + 1, FLOAT_TICKS);
    for tag in ["rider", "swimmer"] {
        run(
            session,
            &format!(r#"tellraw @s {{"nbt":"Fire","entity":"@e[tag={tag},limit=1]"}}"#),
        );
    }
    run(session, "kill @e[type=!player]");
    commands::step_ticks_on_sync(session, session.transcript.time_syncs + 1, FLOAT_TICKS);
    run(session, "tick unfreeze");
}
