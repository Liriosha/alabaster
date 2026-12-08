use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play;

use super::commands::{self, step_ticks_in_phase, synced_command};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scattered_scenarios;
use super::spawned::type_id;

const SETTLE: Duration = Duration::from_millis(1500);
const COD: &str = "minecraft:cod";
const POND: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule mob_drops false",
    "gamemode creative",
    "tp @s 20.5 -60 0.5 -90 0",
    "tick freeze",
    "fill 22 -61 -2 24 -61 2 minecraft:water",
    "summon cod 23.5 -61 0.5 {NoAI:1b,Silent:1b,PersistenceRequired:1b,CustomName:\"Codfrey\",Health:2.5f,Rotation:[0f,0f]}",
    "item replace entity @s weapon.mainhand with minecraft:water_bucket",
];
const BUCKET_CHECK: &str = "data get entity @s SelectedItem";
const TETHERED: &[&str] = &[
    "item replace entity @s weapon.mainhand with minecraft:water_bucket",
    r#"summon cod 22.5 -61 1.5 {NoAI:1b,Silent:1b,PersistenceRequired:1b,Rotation:[0f,0f],Tags:["tethered"],leash:{UUID:[I;-982590778,288635462,-1486187044,-1744291595]}}"#,
];
const DROPPED_LEAD: &[&str] = &[
    "data get entity @e[type=item,limit=1] Item.id",
    "kill @e[type=item]",
];
const STRANDED: &str = "summon cod 27.5 -60 4.5 {NoAI:1b,Air:5s,Rotation:[0f,0f]}";
const BUCKETED: &str = "summon cod 23.5 -61 -1.5 {NoAI:1b,FromBucket:1b,Rotation:[0f,0f]}";
const DROWN_TICKS: u64 = 100;
const RESAVE: &[&str] = &[
    "setblock 24 -64 -8 minecraft:obsidian",
    "setblock 24 -64 -8 minecraft:bedrock",
    "setblock 24 -64 8 minecraft:obsidian",
    "setblock 24 -64 8 minecraft:bedrock",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scattered_scenarios((vanilla, None), (ours, None), "cods", &[(OPERATOR, catch)])
}

fn cods(session: &Session) -> Vec<i32> {
    let kind = type_id(COD);
    session
        .transcript
        .spawned
        .iter()
        .filter(|(_, spawned)| *spawned == kind)
        .map(|(id, _)| *id)
        .collect()
}

fn scoop(target: i32) -> Vec<u8> {
    play::interact(&play::InteractRequest {
        entity: target,
        hand: 0,
        location: [0.0, 0.1, 0.0],
        secondary: false,
    })
}

fn catch(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    commands::run(session, POND);
    let named = cods(session)
        .first()
        .copied()
        .expect("the named cod was summoned");
    session.step("scoops the named cod", &[scoop(named)], SETTLE);
    commands::run(session, &[BUCKET_CHECK]);
    session.transcript.scattered_drops = true;
    commands::run(session, TETHERED);
    let tethered = cods(session)
        .last()
        .copied()
        .expect("the tethered cod was summoned");
    session.step("scoops the tethered cod", &[scoop(tethered)], SETTLE);
    commands::run(session, DROPPED_LEAD);
    let summoned = synced_command(session, STRANDED, SETTLE);
    commands::command_in_phase(session, summoned, BUCKETED, SETTLE);
    step_ticks_in_phase(session, summoned, DROWN_TICKS);
    commands::run(session, RESAVE);
}
