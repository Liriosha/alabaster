use std::net::SocketAddr;
use std::time::Duration;

use calcite_data::entity_data_ids::ABSTRACT_HORSE_DATA_ID_FLAGS;

use super::combat::forgotten;
use super::commands::{self, command_in_phase, step_ticks_in_phase, synced_command};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scattered_scenarios;
use super::spawned::type_id;

pub const GROUP: &str = "melee-reach";
const SETTLE: Duration = Duration::from_millis(1500);
const ZOMBIE: &str = "minecraft:zombie";
const HORSE: &str = "minecraft:horse";

const FIELD: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule mob_drops false",
    "difficulty normal",
    "gamerule advance_time false",
    "time set midnight",
    "tp @s 0.5 -60 0.5 -90 0",
    "gamemode creative",
    "tick freeze",
];
const STEED: &str = r#"summon horse 0.5 -60 0.5 {UUID:[I;7,7,12,1],NoAI:1b,Silent:1b,PersistenceRequired:1b,Rotation:[-90f,0f],Tags:["steed"]}"#;
const SEATED: &[&str] = &["ride @s mount @e[tag=steed,limit=1]"];
const SHORT: &str = r#"summon zombie 0.5 -60 -0.5 {UUID:[I;7,7,12,2],IsBaby:1b,Silent:1b,PersistenceRequired:1b,Tags:["short"],attributes:[{id:"minecraft:movement_speed",base:0.0d},{id:"minecraft:attack_damage",base:1.0d},{id:"minecraft:knockback_resistance",base:1.0d}]}"#;
const TALL: &str = r#"summon zombie 0.5 -60 1.6 {UUID:[I;7,7,12,3],Silent:1b,PersistenceRequired:1b,Tags:["tall"],attributes:[{id:"minecraft:movement_speed",base:0.0d},{id:"minecraft:attack_damage",base:1.0d},{id:"minecraft:knockback_resistance",base:1.0d}]}"#;
const WARM_UP: u64 = 41;
const PROVOKE_SHORT: &[&str] = &[
    "gamemode survival",
    "damage @e[tag=short,limit=1] 1 minecraft:player_attack by @s",
];
const RESTED: &[&str] = &["gamemode creative"];
const PROVOKE_TALL: &[&str] = &[
    "gamemode survival",
    "damage @e[tag=tall,limit=1] 1 minecraft:player_attack by @s",
];
const FIGHT_TICKS: u64 = 30;
const SPARED: &[&str] = &[
    "data get entity @s Health",
    "data get entity @e[tag=short,limit=1] Health",
];
const STRUCK: &[&str] = &[
    "data get entity @s Health",
    "data get entity @e[tag=tall,limit=1] Health",
];
const CALM: &[&str] = &[
    "gamemode creative",
    "ride @s dismount",
    "effect give @s minecraft:instant_health 1 5 true",
];
const GONE: &[&str] = &["kill @e[type=zombie]", "kill @e[type=horse]"];
const DYING_TICKS: u64 = 25;

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scattered_scenarios((vanilla, None), (ours, None), GROUP, &[(OPERATOR, mounted)])
}

fn mounted(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    session.transcript.mask_mob_heads = true;
    session
        .transcript
        .hidden_mover_kinds
        .extend([type_id(ZOMBIE), type_id(HORSE)]);
    commands::run(session, FIELD);
    let summoned = synced_command(session, STEED, SETTLE);
    commands::run(session, SEATED);
    command_in_phase(session, summoned, SHORT, SETTLE);
    step_ticks_in_phase(session, summoned, WARM_UP);
    commands::run(session, PROVOKE_SHORT);
    step_ticks_in_phase(session, summoned, FIGHT_TICKS);
    commands::run(session, SPARED);
    commands::run(session, RESTED);
    command_in_phase(session, summoned, TALL, SETTLE);
    step_ticks_in_phase(session, summoned, WARM_UP);
    commands::run(session, PROVOKE_TALL);
    step_ticks_in_phase(session, summoned, FIGHT_TICKS);
    commands::run(session, STRUCK);
    commands::run(session, CALM);
    forgotten(session);
    session.transcript.hide_system_chat = true;
    session.transcript.dropped_data = vec![ABSTRACT_HORSE_DATA_ID_FLAGS];
    commands::run(session, GONE);
    step_ticks_in_phase(session, summoned, DYING_TICKS);
}
