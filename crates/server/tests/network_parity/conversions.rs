use std::net::SocketAddr;
use std::time::Duration;

use super::commands::{self, command_in_phase, step_ticks_in_phase, synced_command};
use super::join::Session;
use super::mobs::use_on;
use super::players::OPERATOR;
use super::scenario::compare_scattered_scenarios;
use super::spawned::last_spawned;

pub const GROUP: &str = "conversions";
const SETTLE: Duration = Duration::from_millis(1500);
const MOOSHROOM: &str = "minecraft:mooshroom";

const FIELD: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule mob_drops false",
    "gamerule entity_drops false",
    "setblock 20 -61 0 minecraft:water",
    "tp @s 0.5 -60 0.5 0 0",
    "gamemode creative",
    "item replace entity @s weapon.mainhand with minecraft:shears",
    "tick freeze",
];
const POST: &str = r#"summon cow 20.5 -60 4.5 {UUID:[I;7,7,13,1],NoAI:1b,Silent:1b,Tags:["post"]}"#;
const TIED: &str = r#"summon tadpole 20.5 -61 0.5 {UUID:[I;7,7,13,2],NoAI:1b,Silent:1b,Age:23995,Rotation:[0f,0f],Tags:["tied"],leash:{UUID:[I;7,7,13,1]}}"#;
const CARRIER: &str = r#"summon mooshroom 0.5 -60 3.0 {UUID:[I;7,7,13,3],NoAI:1b,Silent:1b,Tags:["carrier"],Passengers:[{id:"minecraft:chicken",UUID:[I;7,7,13,4],NoAI:1b,Silent:1b,Tags:["jockey"]}]}"#;
const RIDER: &str = r#"summon pig -2.0 -60 0.5 {UUID:[I;7,7,13,5],NoAI:1b,Silent:1b,Tags:["steed"],Passengers:[{id:"minecraft:mooshroom",UUID:[I;7,7,13,6],NoAI:1b,Silent:1b,Tags:["rider"]}]}"#;
const TIE_TICKS: u64 = 3;
const SHORN_TICKS: u64 = 4;
const GROW_TICKS: u64 = 3;
const MUSHROOMS_GONE: &[&str] = &["kill @e[type=item]"];
const STILL_TIED: &[&str] = &["execute as @e[type=tadpole,tag=tied] on leasher run say ties"];
const KEPT: &[&str] = &[
    "execute unless entity @e[type=mooshroom]",
    "execute unless entity @e[type=tadpole]",
    "execute as @e[type=frog,tag=tied] on leasher run say holds",
    "execute as @e[type=cow,tag=carrier] on passengers run say rides",
    "execute as @e[type=cow,tag=rider] on vehicle run say carries",
    "data get entity @e[type=frog,tag=tied,limit=1] leash",
];
const GONE: &[&str] = &[
    "kill @e[type=frog]",
    "kill @e[type=chicken]",
    "kill @e[type=cow]",
    "kill @e[type=pig]",
];
const DYING_TICKS: u64 = 25;

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scattered_scenarios((vanilla, None), (ours, None), GROUP, &[(OPERATOR, bonds)])
}

fn shear(session: &mut Session, summoned: u64, name: &'static str, mooshroom: i32) {
    session.step(name, &[use_on(mooshroom)], SETTLE);
    commands::run(session, MUSHROOMS_GONE);
    step_ticks_in_phase(session, summoned, SHORN_TICKS);
}

fn bonds(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    session.transcript.mask_mob_heads = true;
    session.transcript.scattered_drops = true;
    commands::run(session, FIELD);
    let summoned = synced_command(session, POST, SETTLE);
    command_in_phase(session, summoned, CARRIER, SETTLE);
    let carrier = last_spawned(session, MOOSHROOM);
    command_in_phase(session, summoned, RIDER, SETTLE);
    let rider = last_spawned(session, MOOSHROOM);
    shear(
        session,
        summoned,
        "shears a mooshroom carrying a chicken",
        carrier,
    );
    shear(session, summoned, "shears a mooshroom riding a pig", rider);
    command_in_phase(session, summoned, TIED, SETTLE);
    step_ticks_in_phase(session, summoned, TIE_TICKS);
    commands::run(session, STILL_TIED);
    step_ticks_in_phase(session, summoned, GROW_TICKS);
    commands::run(session, KEPT);
    session.transcript.hide_system_chat = true;
    commands::run(session, GONE);
    step_ticks_in_phase(session, summoned, DYING_TICKS);
}
