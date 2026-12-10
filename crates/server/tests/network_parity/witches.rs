use std::net::SocketAddr;
use std::time::Duration;

use super::commands::{self as console, step_ticks_in_phase, synced_command};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scattered_scenarios;

const SETTLE: Duration = Duration::from_millis(1500);
const ARENA: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule mob_drops false",
    "gamemode creative",
    "time set 18000",
    "tp @s 20.5 -60 0.5 -90 0",
    "tick freeze",
    "fill 22 -60 -4 31 -56 4 minecraft:glass hollow",
];
const SOAKED: &str =
    "summon snow_golem 26.5 -59 -1.5 {NoAI:1b,UUID:[I;7,7,3,1],Rotation:[0f,0f],Tags:[\"soaked\"]}";
const BURNING: &str = "summon pig 26.5 -59 1.5 {NoAI:1b,Silent:1b,UUID:[I;7,7,3,2],Fire:300s,Rotation:[0f,0f],Tags:[\"burning\"]}";
const FIRST_TICKS: u64 = 3;
const WATER: &str = r#"summon splash_potion 26.5 -57.5 0.5 {Item:{id:"minecraft:splash_potion",components:{"minecraft:potion_contents":{potion:"minecraft:water"}}}}"#;
const FALL_TICKS: u64 = 12;
const SOAK_CHECKS: &[&str] = &["data get entity @e[tag=soaked,limit=1] Health"];
const DOUSE_CHECKS: &[&str] = &["data get entity @e[tag=burning,limit=1] Fire"];
const WITCHES: &[&str] = &[
    "summon witch 24.5 -59 -2.5 {NoAI:1b,UUID:[I;7,7,3,3],Rotation:[0f,0f],Tags:[\"plain\"]}",
    "summon witch 24.5 -59 2.5 {NoAI:1b,UUID:[I;7,7,3,4],Rotation:[0f,0f],Tags:[\"patrol\"],patrol_target:[I;10,-60,20],PatrolLeader:1b,Patrolling:1b,Wave:3,CanJoinRaid:1b}",
];
const LOOKS: &[&str] = &[
    "data get entity @e[tag=plain,limit=1] Health",
    "data get entity @e[tag=plain,limit=1] Patrolling",
    "data get entity @e[tag=plain,limit=1] CanJoinRaid",
    "data get entity @e[tag=plain,limit=1] Wave",
    "data get entity @e[tag=patrol,limit=1] patrol_target",
    "data get entity @e[tag=patrol,limit=1] PatrolLeader",
    "data get entity @e[tag=patrol,limit=1] Patrolling",
    "data get entity @e[tag=patrol,limit=1] Wave",
    "data get entity @e[tag=patrol,limit=1] CanJoinRaid",
    "data get entity @e[tag=patrol,limit=1] RaidId",
];
const HURTS: &[&str] = &[
    "damage @e[tag=plain,limit=1] 10 minecraft:magic",
    "data get entity @e[tag=plain,limit=1] Health",
    "damage @e[tag=patrol,limit=1] 6 minecraft:generic by @e[tag=patrol,limit=1]",
    "data get entity @e[tag=patrol,limit=1] Health",
    "damage @e[tag=patrol,limit=1] 4 minecraft:generic",
    "data get entity @e[tag=patrol,limit=1] Health",
];
const CLEAR: &[&str] = &["kill @e[type=!player]"];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scattered_scenarios(
        (vanilla, None),
        (ours, None),
        "witches",
        &[(OPERATOR, soak), (OPERATOR, douse), (OPERATOR, witches)],
    )
}

fn soak(session: &mut Session) {
    splash(session, SOAKED, SOAK_CHECKS);
}

fn douse(session: &mut Session) {
    splash(session, BURNING, DOUSE_CHECKS);
}

fn splash(session: &mut Session, target: &str, checks: &[&str]) {
    session.transcript.confirm_teleports = true;
    console::run(session, ARENA);
    let summoned = synced_command(session, target, SETTLE);
    step_ticks_in_phase(session, summoned, FIRST_TICKS);
    console::run(session, &[WATER]);
    step_ticks_in_phase(session, summoned, FALL_TICKS);
    console::run(session, checks);
    console::run(session, CLEAR);
}

fn witches(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    console::run(session, ARENA);
    console::run(session, WITCHES);
    console::run(session, LOOKS);
    console::run(session, HURTS);
    console::run(session, CLEAR);
}
