use std::net::SocketAddr;

use super::commands::{run, step_ticks_at_once};
use super::join::Session;
use super::placement::SETUP;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

pub const GROUP: &str = "mob-waypoints";
const BEACONS: &[&str] = &[
    "gamerule mob_drops false",
    "tick freeze",
    "attribute @s minecraft:waypoint_transmit_range base set 0",
    r#"summon pig 0.5 -60 20.5 {NoAI:1b,Silent:1b,UUID:[I;0,0,0,7],attributes:[{id:"minecraft:waypoint_transmit_range",base:30d}]}"#,
];
const MOVES: &[&str] = &[
    "waypoint list",
    "tp @e[type=pig,limit=1] 0.5 -60 24.5",
    "tp @e[type=pig,limit=1] 0.5 -60 40.5",
    "tp @e[type=pig,limit=1] 0.5 -60 22.5",
    "waypoint modify @e[type=pig,limit=1] color red",
    "waypoint modify @e[type=pig,limit=1] style set minecraft:bowtie",
    "waypoint list",
    "waypoint modify @e[type=pig,limit=1] color reset",
    "waypoint modify @e[type=pig,limit=1] style reset",
    "tp @e[type=pig,limit=1] 0.5 -52 20.5",
];
const SILENCED: &[&str] =
    &["attribute @e[type=pig,limit=1] minecraft:waypoint_transmit_range base set 0"];
const RESTORED: &[&str] =
    &["attribute @e[type=pig,limit=1] minecraft:waypoint_transmit_range base set 30"];
const RIDDEN: &[&str] = &[
    r#"summon cow 4.5 -60 6.5 {NoAI:1b,Silent:1b,UUID:[I;0,0,0,8],attributes:[{id:"minecraft:waypoint_transmit_range",base:30d}]}"#,
];
const RIDING: &[&str] = &["ride @s mount @e[type=cow,limit=1]", "ride @s dismount"];
const SILENT_SHEEP: &[&str] = &[
    "kill @e[type=pig]",
    "kill @e[type=cow]",
    r#"summon sheep 0.5 -60 10.5 {NoAI:1b,Silent:1b,UUID:[I;0,0,0,9]}"#,
    "waypoint modify @e[type=sheep,limit=1] color blue",
    "waypoint list",
    "kill @e[type=sheep]",
];
const DYING: u64 = 21;

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        GROUP,
        &[(OPERATOR, mob_waypoints)],
    )
}

fn mob_waypoints(session: &mut Session) {
    run(session, SETUP);
    run(session, BEACONS);
    step_ticks_at_once(session, 1);
    run(session, MOVES);
    step_ticks_at_once(session, 4);
    run(session, SILENCED);
    step_ticks_at_once(session, 1);
    run(session, RESTORED);
    step_ticks_at_once(session, 1);
    run(session, RIDDEN);
    step_ticks_at_once(session, 1);
    run(session, RIDING);
    run(session, SILENT_SHEEP);
    step_ticks_at_once(session, DYING);
    run(session, &["tick unfreeze"]);
}
