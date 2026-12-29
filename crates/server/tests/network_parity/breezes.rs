use std::net::SocketAddr;
use std::time::Duration;

use super::commands::{self, step_ticks_in_phase, synced_command};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scattered_scenarios;

const SETTLE: Duration = Duration::from_millis(1500);
const DYING: Duration = Duration::from_millis(3500);
const DYING_TICKS: u64 = 25;

const LOOK_SETUP: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamemode creative",
    "tp @s 40.5 -60 0.5 -90 0",
    "tick freeze",
];
const STILL: &str =
    "summon breeze 44.5 -60 0.5 {NoAI:1b,Silent:1b,UUID:[I;7,21,1,1],Rotation:[90f,0f]}";
const LOOKS: &[&str] = &[
    "data get entity 00000007-0000-0015-0000-000100000001",
    "attribute 00000007-0000-0015-0000-000100000001 minecraft:max_health get",
    "attribute 00000007-0000-0015-0000-000100000001 minecraft:movement_speed get",
    "attribute 00000007-0000-0015-0000-000100000001 minecraft:follow_range base get",
    "attribute 00000007-0000-0015-0000-000100000001 minecraft:attack_damage get",
    "damage 00000007-0000-0015-0000-000100000001 4 minecraft:generic",
    "data get entity 00000007-0000-0015-0000-000100000001 Health",
];
const DOOMED: &str = r#"summon breeze 44.5 -60 14.5 {NoAI:1b,UUID:[I;7,21,1,2],Rotation:[90f,0f],DeathLootTable:"minecraft:entities/breeze",DeathLootTableSeed:5L}"#;
const BLOWS: &[&str] = &[
    "damage 00000007-0000-0015-0000-000100000002 3 minecraft:player_attack by @s",
    "data get entity 00000007-0000-0015-0000-000100000002 Health",
    "damage 00000007-0000-0015-0000-000100000002 100 minecraft:player_attack by @s",
];
const LOOK_CLEAR: &[&str] = &[
    "kill @e[type=breeze]",
    "kill @e[type=item]",
    "kill @e[type=experience_orb]",
];

const DEFLECT_SETUP: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamemode creative",
    "tp @s 60.5 -60 -4.5 0 0",
    "tick freeze",
];
const WALL: &str =
    "summon breeze 66.5 -60 0.5 {NoAI:1b,Silent:1b,UUID:[I;7,21,2,1],Rotation:[90f,0f]}";
const ARROW: &str = "summon arrow 62 -59.2 0.5 {UUID:[I;7,21,2,2],Motion:[1.0d,0.0d,0.0d]}";
const SNOWBALL: &str = "summon snowball 62 -59 0.5 {UUID:[I;7,21,2,3],Motion:[0.8d,0.0d,0.0d]}";
const FIREBALL: &str = "summon small_fireball 63 -59 0.5 {UUID:[I;7,21,2,4],Motion:[0.5d,0.0d,0.0d],acceleration_power:0.1d}";
const WIND: &str = "summon wind_charge 63 -59 0.5 {UUID:[I;7,21,2,5],Motion:[0.6d,0.0d,0.0d]}";
const FLIGHT_TICKS: u64 = 8;
const ARROW_LOOKS: &[&str] = &[
    "data get entity 00000007-0000-0015-0000-000200000002 Motion",
    "data get entity 00000007-0000-0015-0000-000200000002 Pos",
    "data get entity 00000007-0000-0015-0000-000200000001 Health",
];
const SNOWBALL_LOOKS: &[&str] = &[
    "data get entity 00000007-0000-0015-0000-000200000003 Motion",
    "data get entity 00000007-0000-0015-0000-000200000003 Pos",
    "data get entity 00000007-0000-0015-0000-000200000001 Health",
];
const FIREBALL_LOOKS: &[&str] = &[
    "data get entity 00000007-0000-0015-0000-000200000004 Motion",
    "data get entity 00000007-0000-0015-0000-000200000004 acceleration_power",
    "data get entity 00000007-0000-0015-0000-000200000004 Pos",
    "kill 00000007-0000-0015-0000-000200000004",
];
const WIND_LOOKS: &[&str] = &[
    "execute if entity 00000007-0000-0015-0000-000200000005",
    "data get entity 00000007-0000-0015-0000-000200000001 Health",
    "data get entity 00000007-0000-0015-0000-000200000001 Motion",
];
const DEFLECT_CLEAR: &[&str] = &[
    "kill @e[type=breeze]",
    "kill @e[type=arrow]",
    "kill @e[type=snowball]",
    "kill @e[type=small_fireball]",
    "kill @e[type=item]",
];

const BURST_SETUP: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamemode creative",
    "tp @s 80.5 -60 -6.5 0 0",
    "tick freeze",
    "setblock 88 -60 0 minecraft:stone",
];
const BYSTANDERS: &[&str] = &[
    "summon pig 86.5 -60 1.5 {NoAI:1b,Silent:1b,UUID:[I;7,21,3,1],Rotation:[0f,0f]}",
    "summon pig 85.5 -60 -0.5 {NoAI:1b,Silent:1b,UUID:[I;7,21,3,2],Rotation:[0f,0f]}",
    "summon breeze 86.5 -60 -1.5 {NoAI:1b,Silent:1b,UUID:[I;7,21,3,3],Rotation:[0f,0f]}",
    "summon breeze 80.5 -60 4.5 {NoAI:1b,Silent:1b,UUID:[I;7,21,3,7],Rotation:[0f,0f]}",
];
const BURST: &str = "summon breeze_wind_charge 84 -59.5 0.5 {UUID:[I;7,21,3,4],Owner:[I;7,21,3,7],Motion:[0.7d,0.0d,0.0d]}";
const BURST_TICKS: u64 = 10;
const BURST_LOOKS: &[&str] = &[
    "execute if entity 00000007-0000-0015-0000-000300000004",
    "data get entity 00000007-0000-0015-0000-000300000001 Motion",
    "data get entity 00000007-0000-0015-0000-000300000002 Motion",
    "data get entity 00000007-0000-0015-0000-000300000003 Motion",
    "data get entity 00000007-0000-0015-0000-000300000003 Health",
];
const STRUCK: &str = "summon breeze_wind_charge 84 -59.5 1.5 {UUID:[I;7,21,3,5],Owner:[I;7,21,3,7],Motion:[0.7d,0.0d,0.0d]}";
const STRUCK_LOOKS: &[&str] = &[
    "data get entity 00000007-0000-0015-0000-000300000001 Health",
    "data get entity 00000007-0000-0015-0000-000300000001 Motion",
];
const HIT_BREEZE: &str = "summon breeze_wind_charge 84 -59.5 -1.5 {UUID:[I;7,21,3,6],Owner:[I;7,21,3,7],Motion:[0.7d,0.0d,0.0d]}";
const HIT_LOOKS: &[&str] = &["data get entity 00000007-0000-0015-0000-000300000003 Health"];
const BURST_CLEAR: &[&str] = &[
    "kill @e[type=pig]",
    "kill @e[type=breeze]",
    "kill @e[type=item]",
    "setblock 88 -60 0 minecraft:air",
];

const SHAFT: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamemode creative",
    "tp @s 100.5 -60 -6.5 0 0",
    "tick freeze",
    "fill 103 -60 -1 105 -50 1 minecraft:glass",
    "fill 104 -60 0 104 -50 0 minecraft:air",
];
const FALLING: &str = "summon breeze 104.5 -54 0.5 {UUID:[I;7,21,4,1],Rotation:[90f,0f]}";
const FALLING_TICKS: u64 = 13;
const LANDING_TICKS: u64 = 1;
const LANDED: &[&str] = &[
    "data get entity 00000007-0000-0015-0000-000400000001 Pos[1]",
    "data get entity 00000007-0000-0015-0000-000400000001 OnGround",
];
const SHAFT_CLEAR: &[&str] = &[
    "kill @e[type=breeze]",
    "fill 103 -60 -1 105 -50 1 minecraft:air",
];
const UNFREEZE: &[&str] = &["tick unfreeze"];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scattered_scenarios(
        (vanilla, None),
        (ours, None),
        "breezes",
        &[
            (OPERATOR, looks),
            (OPERATOR, deflections),
            (OPERATOR, bursts),
            (OPERATOR, fall),
        ],
    )
}

fn looks(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    commands::run(session, LOOK_SETUP);
    let summoned = synced_command(session, STILL, SETTLE);
    step_ticks_in_phase(session, summoned, 5);
    commands::run(session, LOOKS);
    let doomed = synced_command(session, DOOMED, SETTLE);
    step_ticks_in_phase(session, doomed, 5);
    commands::run(session, BLOWS);
    step_ticks_in_phase(session, doomed, DYING_TICKS);
    commands::run(session, LOOK_CLEAR);
    commands::run(session, UNFREEZE);
    session.step("waits for the breezes to die", &[], DYING);
}

fn deflections(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    commands::run(session, DEFLECT_SETUP);
    let wall = synced_command(session, WALL, SETTLE);
    step_ticks_in_phase(session, wall, 2);
    for (shot, looks) in [
        (ARROW, ARROW_LOOKS),
        (SNOWBALL, SNOWBALL_LOOKS),
        (FIREBALL, FIREBALL_LOOKS),
        (WIND, WIND_LOOKS),
    ] {
        let flying = synced_command(session, shot, SETTLE);
        step_ticks_in_phase(session, flying, FLIGHT_TICKS);
        commands::run(session, looks);
    }
    commands::run(session, DEFLECT_CLEAR);
    commands::run(session, UNFREEZE);
    session.step("waits for the breeze to die", &[], DYING);
}

fn bursts(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    commands::run(session, BURST_SETUP);
    let first = BYSTANDERS
        .iter()
        .map(|summon| synced_command(session, summon, SETTLE))
        .min()
        .expect("bystanders spawn");
    step_ticks_in_phase(session, first, 2);
    for (shot, looks) in [
        (BURST, BURST_LOOKS),
        (STRUCK, STRUCK_LOOKS),
        (HIT_BREEZE, HIT_LOOKS),
    ] {
        let flying = synced_command(session, shot, SETTLE);
        step_ticks_in_phase(session, flying, BURST_TICKS);
        commands::run(session, looks);
    }
    commands::run(session, BURST_CLEAR);
    commands::run(session, UNFREEZE);
    session.step("waits for the bystanders to die", &[], DYING);
}

fn fall(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    commands::run(session, SHAFT);
    let summoned = synced_command(session, FALLING, SETTLE);
    step_ticks_in_phase(session, summoned, FALLING_TICKS);
    commands::run(session, LANDED);
    step_ticks_in_phase(session, summoned, LANDING_TICKS);
    commands::run(session, LANDED);
    commands::run(session, SHAFT_CLEAR);
    step_ticks_in_phase(session, summoned, DYING_TICKS);
    commands::run(session, UNFREEZE);
}
