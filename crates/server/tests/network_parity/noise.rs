use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play;

use super::party::{Party, drive_parties};
use super::players::OPERATOR;
use super::sight::short_view;

pub const GROUP: &str = "noise";
pub const VIEW_DISTANCE: u8 = 3;
const GENERATION: Duration = Duration::from_secs(20);
const FAR: &str = "tp @s 3000.5 260 3000.5";

pub fn drive(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    drive_parties((vanilla, None), (ours, None), GROUP, explore)
}

fn explore(party: &mut Party<'_>) {
    party.join(OPERATOR);
    party.step(OPERATOR, "shortens view", &[short_view()]);
    party.confirm_teleports(OPERATOR);
    party.step(
        OPERATOR,
        "flies",
        &[play::chat_command("gamemode creative")],
    );
    party.step(
        OPERATOR,
        "takes off",
        &[play::player_abilities_request(true)],
    );
    party.step_while_generating(
        OPERATOR,
        "travels far away",
        &[play::chat_command(FAR)],
        GENERATION,
    );
    party.leave(OPERATOR);
}
