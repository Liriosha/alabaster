use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play;

use super::combat::sprinted;
use super::commands::{self, step_ticks_at_once};
use super::join::Session;
use super::players::{OPERATOR, uuid_array};
use super::scenario::compare_scenarios;
use super::spawned::type_id;

pub const GROUP: &str = "fall-locations";
const SETTLE: Duration = Duration::from_millis(1500);
const PERFORM_RESPAWN: i32 = 0;
const WOLF: &str = "minecraft:wolf";

const FIELD: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule mob_drops false",
    "gamerule natural_health_regeneration false",
    "tick freeze",
    "setblock -3 -60 0 stone",
    "setblock -4 -60 0 ladder[facing=west]",
    "fill -1 -60 -5 1 -60 -3 barrier",
    "setblock 0 -60 -4 water",
    "setblock 3 -60 4 stone",
    "setblock 2 -60 4 ladder[facing=west]",
    "setblock 2 -59 4 oak_trapdoor[facing=west,open=true]",
    "setblock 6 -60 4 stone",
    "setblock 5 -60 4 vine[east=true]",
    "setblock 8 -60 4 twisting_vines",
    "setblock 10 -59 4 stone",
    "setblock 10 -60 4 weeping_vines",
    "setblock 12 -60 4 scaffolding",
    "setblock 14 -59 4 stone",
    "setblock 14 -60 4 cave_vines",
    "gamemode survival",
    "tp @s -3.5 -60 0.5 -90 0",
];
const PETS: &[(&str, &str)] = &[
    ("hatch", "2.5 -59 4.5"),
    ("vine", "5.5 -60 4.5"),
    ("twisting", "8.5 -60 4.5"),
    ("weeping", "10.5 -60 4.5"),
    ("scaffold", "12.5 -60 4.5"),
    ("cave", "14.5 -60 4.5"),
];
const CLIMB_TICKS: u64 = 5;
const DYING_TICKS: u64 = 25;
const BODY_TICKS: u32 = 30;
const SETTLE_TICKS: u32 = 5;
const FALL: &[&str] = &["damage @s 100 minecraft:fall"];
const SOAKED: &[&str] = &["gamemode survival", "tp @s 0.5 -60 -3.5 -90 0"];
const PRICKED: &[&str] = &["damage @s 6 minecraft:cactus", "setblock 0 -60 -4 air"];
const CLEARED: &[&str] = &["fill -4 -60 -5 14 -59 4 air", "tick unfreeze"];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios((vanilla, None), (ours, None), GROUP, &[(OPERATOR, falls)])
}

fn respawned(session: &mut Session) {
    sprinted(session, BODY_TICKS);
    session.defer_teleports();
    session.step("respawns", &[play::client_command(PERFORM_RESPAWN)], SETTLE);
    session.confirm_teleport();
    session.step("has arrived", &[], SETTLE);
    session.transcript.confirm_teleports = true;
}

fn falls(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    session.transcript.mask_mob_heads = true;
    session.transcript.hidden_mover_kinds.push(type_id(WOLF));
    commands::run(session, FIELD);
    let owner = uuid_array(OPERATOR);
    for (index, (tag, spot)) in PETS.iter().enumerate() {
        let pet = format!(
            "summon wolf {spot} {{UUID:[I;7,7,16,{index}],Owner:{owner},Sitting:1b,NoGravity:1b,Silent:1b,PersistenceRequired:1b,Tags:[\"{tag}\"]}}"
        );
        commands::run(session, &[&pet]);
    }
    step_ticks_at_once(session, CLIMB_TICKS);
    for (tag, _) in PETS {
        commands::run(
            session,
            &[&format!("damage @e[tag={tag},limit=1] 100 minecraft:fall")],
        );
    }
    step_ticks_at_once(session, DYING_TICKS);
    sprinted(session, SETTLE_TICKS);
    commands::run(session, FALL);
    respawned(session);
    commands::run(session, SOAKED);
    sprinted(session, SETTLE_TICKS);
    commands::run(session, PRICKED);
    sprinted(session, SETTLE_TICKS);
    commands::run(session, FALL);
    respawned(session);
    commands::run(session, CLEARED);
}
