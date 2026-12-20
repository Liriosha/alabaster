use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play::{self, MovePlayer};

use super::combat::sprinted;
use super::commands;
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

pub const GROUP: &str = "forced-support";
const SETTLE: Duration = Duration::from_millis(1500);
const OVER_SIGN: [f64; 3] = [0.6, -59.0, 0.5];
const FURTHER: [f64; 3] = [0.7, -59.0, 0.5];
const RESEND_TICKS: u32 = 220;

const FIELD: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamemode creative",
    r#"setblock 0 -60 0 oak_sign{front_text:{messages:["a",{text:"b",color:"red"},"",""]}}"#,
    "tp @s 0.5 -59 0.5 -90 0",
];
const CLEARED: &[&str] = &["setblock 0 -60 0 air", "tp @s 0.5 -60 0.5 -90 0"];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        GROUP,
        &[(OPERATOR, stands_on_air)],
    )
}

fn grounded(position: [f64; 3]) -> [Vec<u8>; 2] {
    let movement = MovePlayer {
        position: Some(position),
        rotation: None,
        on_ground: true,
        horizontal_collision: false,
    };
    [play::move_player(&movement), play::client_tick_end()]
}

fn stands_on_air(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    commands::run(session, FIELD);
    sprinted(session, RESEND_TICKS);
    session.step(
        "claims the ground in the air over a sign and is sent the sign",
        &grounded(OVER_SIGN),
        SETTLE,
    );
    session.step(
        "claims it again before the next resend is due",
        &grounded(FURTHER),
        SETTLE,
    );
    commands::run(session, CLEARED);
}
