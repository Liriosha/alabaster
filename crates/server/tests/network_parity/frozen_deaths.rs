use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play;

use super::commands::{self, command_in_phase, step_ticks_in_phase, synced_command};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

pub const GROUP: &str = "frozen-deaths";
const SETTLE: Duration = Duration::from_millis(1500);
const BODY_GONE: Duration = Duration::from_secs(3);
const PERFORM_RESPAWN: i32 = 0;

const FIELD: &[&str] = &[
    "forceload add 0 0",
    "gamerule mob_drops false",
    "difficulty normal",
    "gamerule advance_time false",
    "time set midnight",
    "fill -1 -60 1 1 -59 2 barrier",
    "fill 0 -60 1 0 -59 1 air",
    "tp @s 0.5 -60 0.5 0 0",
    "gamemode creative",
    "tick freeze",
];
const WITNESS: &str = r#"summon pig 3.5 -60 0.5 {UUID:[I;7,7,15,1],NoAI:1b,Silent:1b,PersistenceRequired:1b,Tags:["witness"]}"#;
const KILLER: &str = r#"summon zombie 0.5 -60 1.6 {UUID:[I;7,7,15,2],OnGround:1b,Silent:1b,PersistenceRequired:1b,Rotation:[180f,0f],Tags:["killer"],attributes:[{id:"minecraft:movement_speed",base:0.0d},{id:"minecraft:attack_damage",base:100.0d},{id:"minecraft:knockback_resistance",base:1.0d}]}"#;
const WARM_UP: u64 = 41;
const PROVOKE: &[&str] = &[
    "gamemode survival",
    "damage @e[tag=killer,limit=1] 1 minecraft:player_attack by @s",
];
const FIGHT_TICKS: u64 = 20;
const SEEN: &[&str] = &[
    "execute if entity @e[tag=witness]",
    "execute if entity @e[tag=killer]",
];
const GONE: &[&str] = &["kill @e[type=pig]", "kill @e[type=zombie]"];
const DYING_TICKS: u64 = 25;
const THAW: &[&str] = &["tick unfreeze", "forceload remove 0 0"];
const VOID: &[&str] = &[
    "difficulty normal",
    "tp @s 0.5 -60 0.5 0 0",
    "gamemode creative",
    "tick freeze",
];
const FALLEN: &str = r#"summon pig 2.5 -130 0.5 {UUID:[I;7,7,15,3],NoAI:1b,Silent:1b,Tags:["fallen"],DeathLootTable:"minecraft:empty",equipment:{mainhand:{id:"minecraft:stick",count:1}},drop_chances:{mainhand:2.0f}}"#;
const FALL_TICKS: u64 = 70;
const FALLEN_GONE: &[&str] = &[
    "execute if entity @e[tag=fallen]",
    "execute if entity @e[type=item]",
    "tick unfreeze",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        GROUP,
        &[(OPERATOR, dies), (OPERATOR, fallen)],
    )
}

fn fallen(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    commands::run(session, VOID);
    let summoned = synced_command(session, FALLEN, SETTLE);
    step_ticks_in_phase(session, summoned, FALL_TICKS);
    commands::run(session, FALLEN_GONE);
}

fn dies(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    session.transcript.mask_mob_heads = true;
    session
        .transcript
        .hidden_mover_kinds
        .push(super::spawned::type_id("minecraft:zombie"));
    commands::run(session, FIELD);
    let summoned = synced_command(session, WITNESS, SETTLE);
    command_in_phase(session, summoned, KILLER, SETTLE);
    step_ticks_in_phase(session, summoned, WARM_UP);
    commands::run(session, PROVOKE);
    step_ticks_in_phase(session, summoned, FIGHT_TICKS);
    session.step("lies dead until its body is gone", &[], BODY_GONE);
    commands::run(session, SEEN);
    session.defer_teleports();
    session.step("respawns", &[play::client_command(PERFORM_RESPAWN)], SETTLE);
    session.confirm_teleport();
    session.step("has arrived", &[], SETTLE);
    session.transcript.confirm_teleports = true;
    commands::run(session, SEEN);
    commands::run(session, GONE);
    step_ticks_in_phase(session, summoned, DYING_TICKS);
    commands::run(session, THAW);
}
