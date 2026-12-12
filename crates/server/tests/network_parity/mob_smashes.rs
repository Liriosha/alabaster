use std::net::SocketAddr;
use std::time::Duration;

use super::combat::forgotten;
use super::commands::{self, command_in_phase, step_ticks_in_phase, synced_command};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scattered_scenarios;
use super::spawned::type_id;

pub const GROUP: &str = "mob-smashes";
const SETTLE: Duration = Duration::from_millis(1500);
const ZOMBIE: &str = "minecraft:zombie";

const FIELD: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule mob_drops false",
    "gamerule natural_health_regeneration false",
    "difficulty normal",
    "gamerule advance_time false",
    "time set midnight",
    "tp @s 0.5 -60 0.5 0 0",
    "gamemode creative",
    "tick freeze",
];
const BYSTANDER: &str = r#"summon pig -1.5 -60 0.5 {UUID:[I;7,7,14,2],NoAI:1b,Silent:1b,PersistenceRequired:1b,Tags:["bystander"]}"#;
const SMASHER: &str = r#"summon zombie 0.5 -59.5 1.6 {UUID:[I;7,7,14,1],NoGravity:1b,Silent:1b,PersistenceRequired:1b,Rotation:[180f,0f],Tags:["smasher"],fall_distance:2.0d,attributes:[{id:"minecraft:movement_speed",base:0.0d},{id:"minecraft:attack_damage",base:1.0d},{id:"minecraft:knockback_resistance",base:1.0d}],equipment:{mainhand:{id:"minecraft:mace",count:1,components:{"minecraft:attribute_modifiers":[]}}}}"#;
const WARM_UP: u64 = 41;
const PROVOKE: &[&str] = &[
    "gamemode survival",
    "damage @e[tag=smasher,limit=1] 1 minecraft:player_attack by @s",
];
const FIRST_BLOW_TICKS: u64 = 30;
const NEXT_BLOW_TICKS: u64 = 20;
const SMASHED: &[&str] = &[
    "data get entity @s Health",
    "data get entity @e[tag=smasher,limit=1] fall_distance",
    "data get entity @e[tag=smasher,limit=1] current_explosion_impact_pos",
    "data get entity @e[tag=smasher,limit=1] Pos",
    "data get entity @e[tag=smasher,limit=1] Motion",
];
const HEAVIER: &[&str] = &[
    "effect give @s minecraft:instant_health 1 5 true",
    "data merge entity @e[tag=smasher,limit=1] {fall_distance:5.5d}",
];
const HEALED: &[&str] = &["effect give @s minecraft:instant_health 1 5 true"];
const SEAT: &str = r#"summon pig 0.5 -60 0.5 {UUID:[I;7,7,14,3],NoAI:1b,Silent:1b,PersistenceRequired:1b,Tags:["seat"]}"#;
const SEATED: &[&str] = &["ride @s mount @e[tag=seat,limit=1]"];
const CALM: &[&str] = &["gamemode creative", "ride @s dismount"];
const DROPPED: &[&str] = &["data merge entity @e[tag=smasher,limit=1] {NoGravity:0b}"];
const LAND_TICKS: u64 = 20;
const LANDED: &[&str] = &[
    "data get entity @e[tag=smasher,limit=1] Health",
    "data get entity @e[tag=smasher,limit=1] fall_distance",
];
const GONE: &[&str] = &["kill @e[type=zombie]", "kill @e[type=pig]"];
const DYING_TICKS: u64 = 25;
const THAW: &[&str] = &["tick unfreeze"];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scattered_scenarios((vanilla, None), (ours, None), GROUP, &[(OPERATOR, smashed)])
}

fn smashed(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    session.transcript.mask_mob_heads = true;
    session.transcript.hidden_mover_kinds.push(type_id(ZOMBIE));
    commands::run(session, FIELD);
    let summoned = synced_command(session, BYSTANDER, SETTLE);
    command_in_phase(session, summoned, SMASHER, SETTLE);
    step_ticks_in_phase(session, summoned, WARM_UP);
    commands::run(session, PROVOKE);
    step_ticks_in_phase(session, summoned, FIRST_BLOW_TICKS);
    commands::run(session, SMASHED);
    commands::run(session, HEAVIER);
    step_ticks_in_phase(session, summoned, NEXT_BLOW_TICKS);
    commands::run(session, SMASHED);
    commands::run(session, HEALED);
    command_in_phase(session, summoned, SEAT, SETTLE);
    commands::run(session, SEATED);
    step_ticks_in_phase(session, summoned, NEXT_BLOW_TICKS);
    commands::run(session, SMASHED);
    commands::run(session, CALM);
    forgotten(session);
    commands::run(session, DROPPED);
    step_ticks_in_phase(session, summoned, LAND_TICKS);
    commands::run(session, LANDED);
    session.transcript.hide_system_chat = true;
    commands::run(session, GONE);
    step_ticks_in_phase(session, summoned, DYING_TICKS);
    commands::run(session, THAW);
}
