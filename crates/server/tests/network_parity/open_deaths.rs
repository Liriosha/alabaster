use std::net::SocketAddr;
use std::time::Duration;

use calcite_data::Direction;
use calcite_protocol::play;

use super::commands;
use super::interaction::{MAIN_HAND, Sequence};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

pub const GROUP: &str = "open-deaths";
const SETTLE: Duration = Duration::from_millis(1500);
const BODY_GONE: Duration = Duration::from_secs(3);
const PERFORM_RESPAWN: i32 = 0;
const CHEST: [i32; 3] = [2, -60, 0];
const TOP: [f32; 3] = [0.5, 1.0, 0.5];

const FIELD: &[&str] = &[
    "gamerule random_tick_speed 0",
    "clear",
    "tp @s 0.5 -60 0.5 -90 0",
    "setblock 2 -60 0 chest[facing=west]",
];
const DEATH: &str = "kill @s";
const SETTLED: &[&str] = &["setblock 2 -60 0 air"];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        GROUP,
        &[(OPERATOR, dies_at_a_chest)],
    )
}

fn dies_at_a_chest(session: &mut Session) {
    let hand = Sequence::default();
    session.transcript.confirm_teleports = true;
    commands::run(session, FIELD);
    session.step(
        "opens the chest",
        &[hand.click(MAIN_HAND, CHEST, Direction::Up, TOP)],
        SETTLE,
    );
    session.step(
        "dies with it open and lies until its body is gone",
        &[play::chat_command(DEATH)],
        BODY_GONE,
    );
    session.defer_teleports();
    session.step("respawns", &[play::client_command(PERFORM_RESPAWN)], SETTLE);
    session.confirm_teleport();
    session.step("has arrived", &[], SETTLE);
    session.transcript.confirm_teleports = true;
    session.step(
        "opens the chest again",
        &[hand.click(MAIN_HAND, CHEST, Direction::Up, TOP)],
        SETTLE,
    );
    let container = session.transcript.container;
    session.step("closes it", &[play::container_close(container)], SETTLE);
    commands::run(session, SETTLED);
}
