use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play::{self, MovePlayer};

use super::commands;
use super::interaction::Sequence;
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

pub const GROUP: &str = "submerged-digs";
const SETTLE: Duration = Duration::from_millis(1500);
const DRY: [f64; 3] = [0.5, -60.0, 0.5];
const WET: [f64; 3] = [1.5, -60.0, 0.5];
const BESIDE_WET: [i32; 3] = [2, -60, 0];
const BESIDE_DRY: [i32; 3] = [-1, -60, 0];

const SCENE: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule block_drops false",
    "tp @s 0.5 -60 0.5 -90 0",
    "gamemode survival",
    "effect give @s minecraft:water_breathing infinite 0 true",
    "attribute @s minecraft:block_break_speed base set 20",
    "tick freeze",
    "setblock 1 -59 0 water",
    "setblock 2 -60 0 dirt",
    "setblock -1 -60 0 dirt",
];
const DUG: &[&str] = &[
    "execute if block 2 -60 0 dirt",
    "execute if block -1 -60 0 dirt",
];
const CLEARED: &[&str] = &[
    "setblock 1 -59 0 air",
    "setblock 2 -60 0 air",
    "setblock -1 -60 0 air",
    "attribute @s minecraft:block_break_speed base reset",
    "effect clear @s",
    "tick unfreeze",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios((vanilla, None), (ours, None), GROUP, &[(OPERATOR, digs)])
}

fn walk(position: [f64; 3]) -> Vec<u8> {
    play::move_player(&MovePlayer {
        position: Some(position),
        rotation: None,
        on_ground: true,
        horizontal_collision: false,
    })
}

fn digs(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    session.transcript.attributes_last = true;
    commands::run(session, SCENE);
    session.step(
        "stands beside the water",
        &[walk(DRY), play::client_tick_end()],
        SETTLE,
    );
    let hand = Sequence::default();
    let under = [
        walk(WET),
        hand.start(BESIDE_WET),
        hand.abort(BESIDE_WET),
        play::client_tick_end(),
    ];
    session.step(
        "steps under the water, digs at once and lets go",
        &under,
        SETTLE,
    );
    commands::run(session, DUG);
    let out = [
        walk(DRY),
        hand.start(BESIDE_DRY),
        hand.abort(BESIDE_DRY),
        play::client_tick_end(),
    ];
    session.step(
        "steps out of the water, digs at once and lets go",
        &out,
        SETTLE,
    );
    commands::run(session, DUG);
    commands::run(session, CLEARED);
    commands::resave_chunks(session, &["1 -59 0"]);
}
