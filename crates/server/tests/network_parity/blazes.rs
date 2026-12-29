use std::net::SocketAddr;
use std::time::Duration;

use super::commands::{self, step_ticks_at_once, step_ticks_in_phase, synced_command};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scattered_scenarios;

const SETTLE: Duration = Duration::from_millis(1500);
const DYING: Duration = Duration::from_millis(3500);

const FLAMES: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule mob_drops false",
    "tp @s 0.5 -60 0.5 0 0",
    r#"summon blaze 2.5 -60 0.5 {NoAI:1b,Rotation:[90f,0f],Tags:["hit"]}"#,
    "fill -4 -60 -4 -2 -60 -2 minecraft:glass",
    "setblock -3 -60 -3 minecraft:water",
    r#"summon blaze -2.5 -60 -2.5 {NoAI:1b,Health:2f,Tags:["soaked"]}"#,
];
const HURTS: &[&str] = &[
    "damage @e[tag=hit,limit=1] 2 minecraft:generic",
    "damage @e[tag=hit,limit=1] 4 minecraft:in_fire",
    "damage @e[tag=hit,limit=1] 4 minecraft:lava",
    "damage @e[tag=hit,limit=1] 3 minecraft:magic",
];
const FLAME_RECORDS: &[&str] = &[
    "data get entity @e[tag=hit,limit=1] Health",
    "execute if entity @e[tag=soaked]",
    "kill @e[type=blaze]",
];

const SHAFT: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule mob_drops false",
    "gamemode creative",
    "tp @s 20.5 -60 0.5 -90 0",
    "tick freeze",
    "fill 23 -60 -1 25 -45 1 minecraft:glass",
    "fill 24 -59 0 24 -45 0 minecraft:air",
];
const FALLING: &str = r#"summon blaze 24.5 -48 0.5 {Rotation:[90f,0f],PersistenceRequired:1b}"#;
const HEIGHT: &[&str] = &[
    "data get entity @e[type=blaze,limit=1] Pos[1]",
    "data get entity @e[type=blaze,limit=1] Motion[1]",
];
const LANDED: &[&str] = &[
    "data get entity @e[type=blaze,limit=1] Pos[1]",
    "execute if entity @e[type=blaze,nbt={OnGround:1b}]",
];

const PERCH: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule mob_drops false",
    "gamerule mob_griefing false",
    "gamemode creative",
    "tp @s -4.5 -60 0.5 -90 0",
    "tick freeze",
    "fill 23 -60 -1 25 -48 1 minecraft:stone",
    "fill 24 -51 0 24 -50 0 minecraft:air",
    "setblock 23 -50 0 minecraft:air",
];
const PERCHED: &str = r#"summon blaze 24.5 -51 0.5 {Rotation:[90f,0f],PersistenceRequired:1b}"#;
const PROVOKE: &[&str] = &[
    "gamemode survival",
    "damage @e[type=blaze,limit=1] 1 minecraft:generic by @s",
];
const QUENCH: &str = "kill @e[type=small_fireball]";
const CHARGE_TICKS: u64 = 60;
const VOLLEY_TICKS: u64 = 14;
const REST_TICKS: u64 = 8;
const CALM: &[&str] = &[
    "gamemode creative",
    "data get entity @e[type=blaze,limit=1] Health",
];
const CLEAR: &[&str] = &["kill @e[type=blaze]"];
const DOUSE_PERCH: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule mob_drops false",
    "gamerule mob_griefing false",
    "gamemode creative",
    "tp @s 34.5 -60 10.5 -90 0",
    "tick freeze",
    "fill 43 -60 9 45 -48 11 minecraft:stone",
    "fill 44 -51 10 44 -50 10 minecraft:air",
    "fill 43 -51 10 43 -50 10 minecraft:air",
];
const DOUSE_PERCHED: &str =
    r#"summon blaze 44.5 -51 10.5 {Rotation:[90f,0f],PersistenceRequired:1b}"#;
const WINDUP_TICKS: u64 = 10;
const DOUSE: &str = r#"summon splash_potion 43.5 -49.9 10.5 {Motion:[0.4d,0d,0d],Item:{id:"minecraft:splash_potion",count:1,components:{"minecraft:potion_contents":{potion:"minecraft:water"}}}}"#;
const DOUSED_TICKS: u64 = 6;
const DOUSED: &[&str] = &[
    "gamemode creative",
    "data get entity @e[type=blaze,limit=1] Health",
    "data get entity @e[type=blaze,limit=1] Fire",
];
const DYING_TICKS: u64 = 25;

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scattered_scenarios(
        (vanilla, None),
        (ours, None),
        "blazes",
        &[
            (OPERATOR, flames),
            (OPERATOR, fall),
            (OPERATOR, doused),
            (OPERATOR, volley),
        ],
    )
}

fn flames(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    commands::run(session, FLAMES);
    session.step("lets the blazes settle", &[], SETTLE);
    commands::run(session, HURTS);
    session.step("waits for the soaked blaze", &[], DYING);
    commands::run(session, FLAME_RECORDS);
    session.step("waits for the blazes to die", &[], DYING);
}

fn fall(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    commands::run(session, SHAFT);
    let summoned = synced_command(session, FALLING, SETTLE);
    for ticks in [1, 2, 3, 5] {
        step_ticks_in_phase(session, summoned, ticks);
        commands::run(session, HEIGHT);
    }
    step_ticks_in_phase(session, summoned, 30);
    commands::run(session, LANDED);
    commands::run(session, CLEAR);
    step_ticks_in_phase(session, summoned, DYING_TICKS);
}

fn volley(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    commands::run(session, PERCH);
    let summoned = synced_command(session, PERCHED, SETTLE);
    step_ticks_in_phase(session, summoned, 2);
    commands::run(session, PROVOKE);
    step_ticks_in_phase(session, summoned, CHARGE_TICKS);
    for _ in 0..VOLLEY_TICKS {
        step_ticks_at_once(session, 1);
        commands::run(session, &[QUENCH]);
    }
    step_ticks_at_once(session, REST_TICKS);
    commands::run(session, CALM);
    commands::run(session, CLEAR);
    step_ticks_in_phase(session, summoned, DYING_TICKS);
}

fn doused(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    commands::run(session, DOUSE_PERCH);
    let summoned = synced_command(session, DOUSE_PERCHED, SETTLE);
    step_ticks_in_phase(session, summoned, 2);
    commands::run(session, PROVOKE);
    step_ticks_in_phase(session, summoned, WINDUP_TICKS);
    commands::run(session, &[DOUSE]);
    step_ticks_in_phase(session, summoned, DOUSED_TICKS);
    commands::run(session, DOUSED);
    commands::run(session, CLEAR);
    step_ticks_in_phase(session, summoned, DYING_TICKS);
}
