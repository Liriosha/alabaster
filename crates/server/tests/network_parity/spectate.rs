use std::net::SocketAddr;

use calcite_protocol::play;

use super::combat::{MEDIC, OPERATOR_STOPS, WATCHER_STOPS, command, creep};
use super::commands::suggest;
use super::party::{Party, compare_parties};
use super::players::OPERATOR;
use super::sight::short_view;

const FIRST_TRIES: &[&str] = &[
    "spectate",
    "spectate Medic",
    "gamemode spectator",
    "spectate Operator",
    "spectate Nobody",
    "spectate Medic Nobody",
    "spectate Medic",
];
const WHILE_SPECTATING: &[&str] = &[
    "spectate Medic",
    "spectate Operator Operator",
    "spectate Medic Medic",
    "spectate Operator Medic",
];
const SPECTATE_SUGGESTIONS: &[&str] = &["/spectate ", "/spectate Medic ", "/spectate Medic O"];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), "spectate", spectate)
}

fn sneak(party: &mut Party<'_>, shift: bool) {
    let label = if shift { "sneaks" } else { "stands up" };
    party.step(
        OPERATOR,
        label,
        &[play::player_input(shift), play::client_tick_end()],
    );
}

fn spectate(party: &mut Party<'_>) {
    party.join(OPERATOR);
    party.session(OPERATOR).transcript.confirm_teleports = true;
    party.step(OPERATOR, "shortens view", &[short_view()]);
    creep(party, OPERATOR, &OPERATOR_STOPS);
    party.join(MEDIC);
    party.step(MEDIC, "shortens view", &[short_view()]);
    creep(party, MEDIC, &WATCHER_STOPS);
    for line in FIRST_TRIES {
        command(party, OPERATOR, &[line]);
    }
    creep(party, MEDIC, &[[8.5, 0.5]]);
    for line in WHILE_SPECTATING {
        command(party, OPERATOR, &[line]);
    }
    sneak(party, true);
    sneak(party, false);
    command(party, OPERATOR, &["spectate Medic"]);
    command(party, OPERATOR, &["gamemode survival"]);
    command(party, OPERATOR, &["gamemode spectator"]);
    command(party, OPERATOR, &["spectate Medic"]);
    command(party, OPERATOR, &["tp @s ~ ~5 ~"]);
    command(party, OPERATOR, &["spectate Medic"]);
    command(party, OPERATOR, &["spectate"]);
    command(party, OPERATOR, &["spectate"]);
    command(party, OPERATOR, &["spectate Medic"]);
    party.leave(MEDIC);
    command(party, OPERATOR, &["spectate"]);
    suggest(party.session(OPERATOR), SPECTATE_SUGGESTIONS);
}
