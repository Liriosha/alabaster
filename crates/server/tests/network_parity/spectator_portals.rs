use std::net::SocketAddr;
use std::time::Duration;

use super::commands;
use super::interaction::Sequence;
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

pub const GROUP: &str = "spectator-portals";
const SETTLE: Duration = Duration::from_millis(1500);
const CLOSED: [i32; 3] = [2, -59, -1];
const OPEN: [i32; 3] = [2, -59, 1];

const SCENE: &[&str] = &[
    "gamerule random_tick_speed 0",
    "tp @s 0.5 -60 0.5 -90 0",
    "setblock 2 -59 -1 end_gateway",
    "setblock 2 -59 1 end_gateway{exit_portal:[I;20,-60,0],ExactTeleport:1b}",
    "gamemode spectator",
];
const ARRIVED: &[&str] = &["data get entity @s Pos"];
const DONE: &[&str] = &[
    "tp @s 0.5 -60 0.5 -90 0",
    "gamemode survival",
    "setblock 2 -59 -1 air",
    "setblock 2 -59 1 air",
];

const ARRIVAL: Duration = Duration::from_secs(4);
const NETHER_PORTAL: [i32; 3] = [4, -59, 6];
const NETHER_FRAME: &[&str] = &[
    "gamerule random_tick_speed 0",
    "tp @s 0.5 -60 6.5 -90 0",
    "fill 4 -60 5 4 -55 9 obsidian",
    "fill 4 -59 6 4 -56 8 air",
    "fill 4 -59 6 4 -56 8 nether_portal[axis=z]",
    "gamemode spectator",
];
const NETHER_SIDE: &[&str] = &[
    "data get entity @s Pos",
    "data get entity @s Dimension",
    "data get entity @s PortalCooldown",
];
const NETHER_DONE: &[&str] = &[
    "execute in minecraft:overworld run tp @s 0.5 -60 0.5 -90 0",
    "gamemode survival",
    "fill 4 -60 5 4 -55 9 air",
];
const END_PORTAL: [i32; 3] = [2, -60, -6];
const SPIKE_CHUNKS: [[i32; 2]; 11] = [
    [2, 0],
    [2, 1],
    [0, 2],
    [-1, 2],
    [-3, 1],
    [-3, 0],
    [-3, -1],
    [-3, -2],
    [-1, -3],
    [0, -3],
    [2, -2],
];
const CHUNK: i32 = 16;
const CHUNK_MIDDLE: i32 = 8;
const SPIKE_WAIT: Duration = Duration::from_secs(4);
const END_VIEW: &[&str] = &[
    "execute in minecraft:the_end run forceload add -64 -160 111 175",
    "execute in minecraft:the_end run forceload add 112 -160 271 175",
];
const VIEW_WAIT: Duration = Duration::from_secs(15);
const END_POOL: &[&str] = &[
    "gamerule random_tick_speed 0",
    "tp @s 0.5 -60 -5.5 -90 0",
    "setblock 2 -60 -6 end_portal",
    "gamemode spectator",
];
const END_SIDE: &[&str] = &["data get entity @s Pos", "data get entity @s Dimension"];
const END_DONE: &[&str] = &[
    "execute in minecraft:overworld run tp @s 0.5 -60 0.5 -90 0",
    "execute in minecraft:the_end run forceload remove all",
    "tick unfreeze",
    "gamemode survival",
    "setblock 2 -60 -6 air",
];

pub fn unsettled_light(dimension: &str, _x: i32, _z: i32) -> bool {
    dimension.ends_with("the_end")
}

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        GROUP,
        &[(OPERATOR, clicks), (OPERATOR, nether), (OPERATOR, end)],
    )
}

fn clicks(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    commands::run(session, SCENE);
    let hand = Sequence::default();
    session.step(
        "clicks a gateway that leads nowhere",
        &[hand.place_on_top(CLOSED)],
        SETTLE,
    );
    commands::run(session, ARRIVED);
    session.step(
        "clicks a gateway with an exit",
        &[hand.place_on_top(OPEN)],
        SETTLE,
    );
    commands::run(session, ARRIVED);
    commands::run(session, DONE);
}

fn nether(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    commands::run(session, NETHER_FRAME);
    let hand = Sequence::default();
    session.step(
        "clicks a nether portal",
        &[hand.place_on_top(NETHER_PORTAL)],
        ARRIVAL,
    );
    commands::run(session, NETHER_SIDE);
    commands::run(session, NETHER_DONE);
}

fn end(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    commands::run(session, &["tick freeze"]);
    for [x, z] in SPIKE_CHUNKS {
        let command = format!(
            "execute in minecraft:the_end run forceload add {} {}",
            x * CHUNK + CHUNK_MIDDLE,
            z * CHUNK + CHUNK_MIDDLE
        );
        session.step(
            &format!("/{command}"),
            &[calcite_protocol::play::chat_command(&command)],
            SPIKE_WAIT,
        );
    }
    for command in END_VIEW {
        session.step(
            &format!("/{command}"),
            &[calcite_protocol::play::chat_command(command)],
            VIEW_WAIT,
        );
    }
    commands::run(session, END_POOL);
    let hand = Sequence::default();
    session.step(
        "clicks an end portal",
        &[hand.place_on_top(END_PORTAL)],
        ARRIVAL,
    );
    commands::run(session, END_SIDE);
    commands::run(session, END_DONE);
}
