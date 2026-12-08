use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play::{self, MovePlayer};

use super::commands;
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

pub const GROUP: &str = "jump-scores";
const SETTLE: Duration = Duration::from_millis(1500);
const INTO_WALL: [f64; 3] = [1.6, -59.58, 0.5];

const FIELD: &[&str] = &[
    "gamemode survival",
    "scoreboard objectives add jumps minecraft.custom:minecraft.jump",
    "scoreboard objectives setdisplay sidebar jumps",
    "fill 1 -61 -1 1 -58 1 minecraft:stone",
    "tp @s 0.5 -60 0.5 -90 0",
];
const AFTER: &[&str] = &["scoreboard players list @s"];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios((vanilla, None), (ours, None), GROUP, &[(OPERATOR, score)])
}

fn score(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    commands::run(session, FIELD);
    let jump = MovePlayer {
        position: Some(INTO_WALL),
        rotation: None,
        on_ground: false,
        horizontal_collision: true,
    };
    session.step(
        "jumps into a wall and is put back",
        &[play::move_player(&jump), play::client_tick_end()],
        SETTLE,
    );
    commands::run(session, AFTER);
}
