use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play;

use super::commands;
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

pub const GROUP: &str = "effect-hooks";
const DYING: Duration = Duration::from_millis(3500);
const SETTLE: Duration = Duration::from_millis(1500);
const BRIEF: Duration = Duration::from_millis(250);
const PERFORM_RESPAWN: i32 = 0;
const KILL: &str = "kill @s";
const GUSTY: &[&str] = &[
    "difficulty normal",
    "tp @s 0.5 -60 0.5 0 0",
    "setblock 2 -60 0 minecraft:lever[face=floor]",
    "effect give @s minecraft:wind_charged infinite 0 true",
    "gamemode survival",
];
const BURST: &[&str] = &[
    "execute if block 2 -60 0 minecraft:lever[powered=true]",
    "effect give @s minecraft:wind_charged infinite 0 true",
];
const BURST_AGAIN: &[&str] = &[
    "execute if block 2 -60 0 minecraft:lever[powered=false]",
    "gamemode creative",
    "setblock 2 -60 0 minecraft:air",
];
const PEN: &[&str] = &[
    "forceload add 192 0",
    "setblock 201 -60 0 minecraft:lever[face=floor]",
    r#"summon pig 200.5 -60 0.5 {NoAI:1b,Silent:1b,DeathLootTable:"minecraft:empty",Tags:["gusty"],active_effects:[{id:"minecraft:wind_charged",duration:-1}]}"#,
    r#"summon pig 197.5 -60 14.5 {NoAI:1b,Silent:1b,DeathLootTable:"minecraft:empty",Tags:["weaver"],active_effects:[{id:"minecraft:weaving",duration:-1}]}"#,
    r#"summon pig 203.5 -60 14.5 {NoAI:1b,Silent:1b,DeathLootTable:"minecraft:empty",Tags:["weaver"],active_effects:[{id:"minecraft:weaving",duration:-1}]}"#,
    r#"summon pig 196.5 -60 0.5 {NoAI:1b,Silent:1b,DeathLootTable:"minecraft:empty",Tags:["infested"],Health:1024f,attributes:[{id:"minecraft:max_health",base:1024d}],active_effects:[{id:"minecraft:infested",duration:-1}]}"#,
];
const HOOKED: &[&str] = &[
    "kill @e[tag=gusty]",
    "kill @e[tag=weaver]",
    "function hooks:infest",
];
const LOOKS: &[&str] = &[
    "execute if block 201 -60 0 minecraft:lever[powered=true]",
    "function hooks:woven",
    "execute if entity @e[type=silverfish,x=186,y=-64,z=-10,dx=20,dy=10,dz=20] run say infested",
    "function hooks:clean",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        GROUP,
        &[(OPERATOR, gusts), (OPERATOR, hook)],
    )
}

fn hook(session: &mut Session) {
    commands::run(session, PEN);
    for command in HOOKED {
        session.step(
            &format!("/{command}"),
            &[calcite_protocol::play::chat_command(command)],
            DYING,
        );
    }
    commands::run(session, LOOKS);
    session.step("waits for the cleanup", &[], DYING);
    commands::run(session, &["forceload remove 192 0"]);
}

fn gusts(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    commands::run(session, GUSTY);
    session.step(
        "lies dead until its body is gone",
        &[play::chat_command(KILL)],
        SETTLE,
    );
    commands::run(session, &BURST[..1]);
    respawn(session, &[play::client_command(PERFORM_RESPAWN)]);
    commands::run(session, &BURST[1..]);
    session.step("dies", &[play::chat_command(KILL)], BRIEF);
    respawn(session, &[play::client_command(PERFORM_RESPAWN)]);
    commands::run(session, BURST_AGAIN);
}

fn respawn(session: &mut Session, packets: &[Vec<u8>]) {
    session.defer_teleports();
    session.step("respawns", packets, SETTLE);
    session.confirm_teleport();
    session.step("has arrived", &[], SETTLE);
    session.transcript.confirm_teleports = true;
}
