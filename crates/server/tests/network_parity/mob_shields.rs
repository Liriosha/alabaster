use std::net::SocketAddr;
use std::time::Duration;

use super::commands::{self, step_ticks_in_phase, synced_command};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;
use super::spawned::type_id;

pub const GROUP: &str = "mob-shields";
const SKELETON: &str = "minecraft:skeleton";
const SETTLE: Duration = Duration::from_millis(1500);
const CELL: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule mob_drops false",
    "gamerule advance_time false",
    "time set midnight",
    "difficulty normal",
    "tp @s 0.5 -60 0.5 -90 0",
    "gamemode creative",
    "tick freeze",
];
const WALLED: &str = r#"summon skeleton 4.5 -60 -1.5 {UUID:[I;7,7,8,1],Silent:1b,PersistenceRequired:1b,Rotation:[90f,0f],Tags:["walled"],attributes:[{id:"minecraft:movement_speed",base:0.0d}],equipment:{mainhand:{id:"minecraft:bow",components:{"minecraft:blocks_attacks":{block_sound:"minecraft:item.shield.block"}}}}}"#;
const HALVED: &str = r#"summon skeleton 4.5 -60 2.5 {UUID:[I;7,7,8,2],Silent:1b,PersistenceRequired:1b,Rotation:[90f,0f],Tags:["halved"],attributes:[{id:"minecraft:movement_speed",base:0.0d}],equipment:{mainhand:{id:"minecraft:bow",components:{"minecraft:blocks_attacks":{block_sound:"minecraft:item.shield.block",damage_reductions:[{base:0f,factor:0.5f}]}}}}}"#;
const PROVOKE: &[&str] = &[
    "gamemode survival",
    "damage @e[tag=walled,limit=1] 1 minecraft:player_attack by @s",
    "damage @e[tag=halved,limit=1] 1 minecraft:player_attack by @s",
];
const DRAWING_TICKS: u64 = 12;
const STRIKES: &[&str] = &[
    "damage @e[tag=walled,limit=1] 2 minecraft:player_attack by @s",
    "damage @e[tag=halved,limit=1] 4 minecraft:player_attack by @s",
];
const STRUCK: &[&str] = &[
    "data get entity @e[tag=walled,limit=1] Health",
    "data get entity @e[tag=halved,limit=1] Health",
    "data get entity @e[tag=halved,limit=1] Motion",
];
const FLY_TICKS: u64 = 2;
const GONE: &[&str] = &["gamemode creative", "kill @e[type=skeleton]"];
const DYING_TICKS: u64 = 25;

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios((vanilla, None), (ours, None), GROUP, &[(OPERATOR, blocked)])
}

fn blocked(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    session.transcript.mask_mob_heads = true;
    session
        .transcript
        .hidden_mover_kinds
        .push(type_id(SKELETON));
    commands::run(session, CELL);
    let summoned = synced_command(session, WALLED, SETTLE);
    commands::run(session, &[HALVED]);
    commands::run(session, PROVOKE);
    session.transcript.hide_mover_gear = true;
    step_ticks_in_phase(session, summoned, DRAWING_TICKS);
    session.transcript.hide_mover_gear = false;
    commands::run(session, STRIKES);
    commands::run(session, STRUCK);
    step_ticks_in_phase(session, summoned, FLY_TICKS);
    session.transcript.hide_system_chat = true;
    commands::run(session, GONE);
    step_ticks_in_phase(session, summoned, DYING_TICKS);
}
