use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play;

use super::commands::{self, command_in_phase, step_ticks_in_phase, synced_command};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scattered_scenarios;
use super::spawned::type_id;

const SETTLE: Duration = Duration::from_millis(1500);
const TURTLE: &str = "minecraft:turtle";
const BEACH: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamemode creative",
    "tp @s 31.5 -60 0.5 90 0",
    "tick freeze",
    "fill 25 -61 -6 27 -61 6 minecraft:water",
    "fill 18 -61 -6 22 -61 6 minecraft:sand",
];
const ADULT: &str = "summon turtle 23.5 -60 -3.5 {Silent:1b,Rotation:[-90f,0f],UUID:[I;1,2,3,6]}";
const BABY: &str =
    "summon turtle 23.5 -60 4.5 {Silent:1b,Age:-24000,Rotation:[-90f,0f],UUID:[I;1,2,3,7]}";
const BAIT: &[&str] = &["item replace entity @s weapon.mainhand with minecraft:seagrass 8"];
const STILL: &str = "data merge entity @e[type=turtle,limit=2,sort=nearest] {NoAI:1b}";
const NURSERY: &[&str] = &[
    "summon turtle 30.5 -60 3.5 {NoAI:1b,Silent:1b,Age:-3,UUID:[I;1,2,3,8]}",
    "summon turtle 30.5 -60 -2.5 {NoAI:1b,Silent:1b,UUID:[I;1,2,3,9]}",
    "summon turtle 32.5 -60 -2.5 {NoAI:1b,Silent:1b,has_egg:1b,home_pos:[I;20,-60,0],UUID:[I;1,2,3,10]}",
];
const CHECKS: &[&str] = &[
    "data get entity @e[type=turtle,limit=1,sort=nearest] home_pos",
    "data get entity 00000001-0000-0002-0000-00030000000a has_egg",
    "data get entity 00000001-0000-0002-0000-00030000000a home_pos",
    "data get entity 00000001-0000-0002-0000-000300000009 InLove",
    "data get entity 00000001-0000-0002-0000-000300000008 Age",
];
const RESAVE: &[&str] = &[
    "setblock 24 -64 -8 minecraft:obsidian",
    "setblock 24 -64 -8 minecraft:bedrock",
    "setblock 24 -64 8 minecraft:obsidian",
    "setblock 24 -64 8 minecraft:bedrock",
];
const TEMPTED_TICKS: u64 = 60;
const GROW_TICKS: u64 = 40;

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scattered_scenarios(
        (vanilla, None),
        (ours, None),
        "turtles",
        &[(OPERATOR, tempt)],
    )
}

fn turtles(session: &Session) -> Vec<i32> {
    let kind = type_id(TURTLE);
    session
        .transcript
        .spawned
        .iter()
        .filter(|(_, spawned)| *spawned == kind)
        .map(|(id, _)| *id)
        .collect()
}

fn feed(target: i32) -> Vec<u8> {
    play::interact(&play::InteractRequest {
        entity: target,
        hand: 0,
        location: [0.0, 0.2, 0.0],
        secondary: false,
    })
}

fn tempt(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    session.transcript.scattered_drops = true;
    commands::run(session, BEACH);
    let summoned = synced_command(session, ADULT, SETTLE);
    command_in_phase(session, summoned, BABY, SETTLE);
    commands::run(session, BAIT);
    step_ticks_in_phase(session, summoned, TEMPTED_TICKS);
    commands::run(session, &[STILL]);
    commands::run(session, NURSERY);
    let spawned = turtles(session);
    for &turtle in spawned.iter().skip(2) {
        session.step("feeds a turtle seagrass", &[feed(turtle)], SETTLE);
    }
    step_ticks_in_phase(session, summoned, GROW_TICKS);
    commands::run(session, CHECKS);
    commands::run(session, RESAVE);
}
