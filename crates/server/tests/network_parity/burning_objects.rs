use std::net::SocketAddr;
use std::time::Duration;

use super::commands::{self, command_in_phase, step_ticks_in_phase, synced_command};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scattered_scenarios;

pub const GROUP: &str = "burning-objects";
const SETTLE: Duration = Duration::from_millis(1500);

const FIELD: &[&str] = &[
    "gamerule random_tick_speed 0",
    "tp @s 0.5 -60 0.5 0 0",
    "gamemode creative",
    "tick freeze",
];
const STICK: &str = r#"summon item 6.5 -60 0.5 {Item:{id:"minecraft:stick"},PickupDelay:32767,Fire:100s,Tags:["burning"]}"#;
const BOAT: &str = r#"summon oak_boat 6.5 -60 6.5 {Fire:100s,Tags:["burning"]}"#;
const ORB: &str = r#"summon experience_orb 14.5 -60 14.5 {Value:3,Fire:100s,Tags:["burning"]}"#;
const SNOWBALL: &str = r#"summon snowball 0.5 -40 14.5 {Fire:100s,NoGravity:1b,Tags:["burning"]}"#;
const HALF_BURNT_TICKS: u64 = 45;
const BURNT_TICKS: u64 = 60;
const LEFT: &[&str] = &[
    "execute if entity @e[type=item,tag=burning]",
    "execute if entity @e[type=experience_orb,tag=burning]",
    "execute if entity @e[type=oak_boat,tag=burning]",
    "execute if entity @e[type=snowball,tag=burning]",
];
const DONE: &[&str] = &["kill @e[tag=burning]", "tick unfreeze"];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scattered_scenarios((vanilla, None), (ours, None), GROUP, &[(OPERATOR, burnt)])
}

fn burnt(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    commands::run(session, FIELD);
    let summoned = synced_command(session, STICK, SETTLE);
    command_in_phase(session, summoned, BOAT, SETTLE);
    command_in_phase(session, summoned, ORB, SETTLE);
    command_in_phase(session, summoned, SNOWBALL, SETTLE);
    step_ticks_in_phase(session, summoned, HALF_BURNT_TICKS);
    commands::run(session, LEFT);
    step_ticks_in_phase(session, summoned, BURNT_TICKS);
    commands::run(session, LEFT);
    commands::run(session, DONE);
}
