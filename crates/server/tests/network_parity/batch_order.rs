use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play;

use super::commands;
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

pub const GROUP: &str = "batch-order";
const SETTLE: Duration = Duration::from_millis(1500);
const PERFORM_RESPAWN: i32 = 0;
const KILL: &str = "kill @s";
const HEALTH: &str = "data get entity @s Health";

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios((vanilla, None), (ours, None), GROUP, &[(OPERATOR, batches)])
}

fn batches(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    session.step(
        "lies dead until its body is gone",
        &[play::chat_command(KILL)],
        SETTLE,
    );
    respawn(
        session,
        "asks its health and respawns in one write",
        &[
            play::chat_command(HEALTH),
            play::client_command(PERFORM_RESPAWN),
        ],
    );
    commands::run(session, &[HEALTH]);
    session.step("lies dead again", &[play::chat_command(KILL)], SETTLE);
    respawn(
        session,
        "respawns and asks its health in one write",
        &[
            play::client_command(PERFORM_RESPAWN),
            play::chat_command(HEALTH),
        ],
    );
    commands::run(session, &[HEALTH]);
}

fn respawn(session: &mut Session, label: &str, packets: &[Vec<u8>]) {
    session.defer_teleports();
    session.step(label, packets, SETTLE);
    session.confirm_teleport();
    session.step("has arrived", &[], SETTLE);
    session.transcript.confirm_teleports = true;
}
