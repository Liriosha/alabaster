use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play::{self, MovePlayer};

use super::commands::step_ticks_in_phase;
use super::interaction::{MAIN_HAND, Sequence};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;
use super::stepping::synced_step;

const STAND: [f64; 3] = [0.5, -60.0, 0.5];
const SETTLE: Duration = Duration::from_millis(1500);
const FLIGHT_TICKS: u64 = 40;
const DISCARD_TICKS: u64 = 2;
const EAST: [f32; 2] = [-90.0, 0.0];
const SCENE: &[&str] = &[
    "tp @s 0.5 -60 0.5 -90 0",
    "fill 1 -61 -6 24 -61 6 stone",
    "item replace entity @s weapon.mainhand with fishing_rod",
    "item replace entity @s hotbar.1 with stick",
    "tick freeze",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "fishing",
        &[(OPERATOR, fish)],
    )
}

fn fish(session: &mut Session) {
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
    let hand = Sequence::default();
    let cast = synced_step(
        session,
        "casts onto the ground",
        &[hand.use_item(MAIN_HAND, EAST)],
        SETTLE,
    );
    step_ticks_in_phase(session, cast, FLIGHT_TICKS);
    synced_step(
        session,
        "reels in from the ground",
        &[hand.use_item(MAIN_HAND, EAST)],
        SETTLE,
    );
    synced_step(
        session,
        "casts and reels at once",
        &[
            hand.use_item(MAIN_HAND, EAST),
            hand.use_item(MAIN_HAND, EAST),
        ],
        SETTLE,
    );
    let recast = synced_step(
        session,
        "casts again",
        &[hand.use_item(MAIN_HAND, EAST)],
        SETTLE,
    );
    session.step("puts the rod away", &[play::set_carried_item(1)], SETTLE);
    step_ticks_in_phase(session, recast, DISCARD_TICKS);
}
