use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play::{self, MovePlayer};

use super::commands::step_ticks_at_once;
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

const STAND: [f64; 3] = [5.5, -60.0, 5.5];
const SETTLE: Duration = Duration::from_millis(1500);
const CHOKE_TICKS: u64 = 480;
const POTION_TICKS: u64 = 400;
const COLUMN_TICKS: u64 = 160;
const SCENE: &[&str] = &[
    "gamerule natural_health_regeneration false",
    "gamerule random_tick_speed 0",
    "gamemode survival",
    "tp @s 0.5 -60 0.5 0 0",
    "fill 4 -60 4 6 -59 6 glass",
    "fill 5 -60 5 5 -59 5 air",
    "tp @s 5.5 -60 5.5 0 0",
    "scoreboard objectives add air air",
    "scoreboard objectives setdisplay sidebar air",
    "tick freeze",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "drowning",
        &[(OPERATOR, drown)],
    )
}

fn drown(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    for command in SCENE {
        session.step(
            &format!("/{command}"),
            &[play::chat_command(command)],
            SETTLE,
        );
    }
    let stand = MovePlayer {
        position: Some(STAND),
        rotation: None,
        on_ground: true,
        horizontal_collision: false,
    };
    session.step(
        "stands still",
        &[play::move_player(&stand), play::client_tick_end()],
        SETTLE,
    );
    for (plan, ticks) in [
        ("choke", CHOKE_TICKS),
        ("potions", POTION_TICKS),
        ("column", COLUMN_TICKS),
    ] {
        let command = format!("function drowning:{plan}");
        session.step(
            &format!("/{command}"),
            &[play::chat_command(&command)],
            SETTLE,
        );
        step_ticks_at_once(session, ticks);
    }
    session.step(
        "/tick unfreeze",
        &[play::chat_command("tick unfreeze")],
        SETTLE,
    );
}
