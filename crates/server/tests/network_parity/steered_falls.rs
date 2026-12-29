use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play::{self, MoveVehicle};

use super::commands;
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

pub const GROUP: &str = "steered-falls";
const SETTLE: Duration = Duration::from_millis(1500);

const FIELD: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule mob_drops false",
    "clear",
    "tp @s 0.5 -60 0.5 -90 0",
    "setblock 5 -59 0 stone",
    "setblock 4 -59 0 vine[east=true]",
    "give @s minecraft:carrot_on_a_stick",
    r#"summon pig 4.5 -55 0.5 {UUID:[I;7,7,17,1],NoAI:1b,Silent:1b,PersistenceRequired:1b,Rotation:[-90f,0f],Tags:["steed"],equipment:{saddle:{id:"minecraft:saddle"}}}"#,
    "ride @s mount @e[tag=steed,limit=1]",
];
const DROP: [f64; 6] = [-56.0, -57.0, -58.0, -59.0, -59.5, -60.0];
const LANDED: &[&str] = &[
    "data get entity @e[tag=steed,limit=1] Health",
    "data get entity @e[tag=steed,limit=1] fall_distance",
];
const CLEARED: &[&str] = &[
    "ride @s dismount",
    "kill @e[tag=steed]",
    "fill 4 -59 0 5 -59 0 air",
    "clear",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        GROUP,
        &[(OPERATOR, falls_past_a_vine)],
    )
}

fn falls_past_a_vine(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    commands::run(session, FIELD);
    session.step("has mounted", &[], SETTLE);
    let last = DROP.len() - 1;
    let drops: Vec<Vec<u8>> = DROP
        .iter()
        .enumerate()
        .map(|(index, &y)| {
            play::move_vehicle(&MoveVehicle {
                position: [4.5, y, 0.5],
                rotation: [-90.0, 0.0],
                on_ground: index == last,
            })
        })
        .collect();
    session.step(
        "drops the pig through a vine onto the ground",
        &drops,
        SETTLE,
    );
    commands::run(session, LANDED);
    commands::run(session, CLEARED);
    session.step("the pig is gone", &[], SETTLE);
}
