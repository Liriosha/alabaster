use std::net::SocketAddr;

use super::combat::{MEDIC, OPERATOR_STOPS, WATCHER_STOPS, command, creep};
use super::commands::suggest;
use super::party::{Party, compare_parties};
use super::players::OPERATOR;
use super::sight::short_view;

const ERRORS: &[&str] = &[
    "spreadplayers 8 8 0 1 false Nobody",
    "spreadplayers 8 8 -1 1 false @s",
    "spreadplayers 8 8 0 0.5 false @s",
    "spreadplayers 8 8 0 1 under -100 false @s",
    "spreadplayers 8 8 0 1 under -64 maybe @s",
    "spreadplayers 8",
];
const PILLARS: &[&str] = &["fill 7 -60 7 9 -58 9 glass", "fill 8 -60 8 8 -58 8 air"];
const TEAMS: &[&str] = &[
    "team add blue",
    "team join blue Operator",
    "team join blue Medic",
];
const QUIET: [&str; 2] = [
    "minecraft:waypoint_receive_range",
    "minecraft:waypoint_transmit_range",
];
const SPREADS: &[&str] = &[
    "spreadplayers 8 8 0 1 under -58 false Operator",
    "spreadplayers 8 8 0 1 under -58 true @a",
    "spreadplayers 8 8 0 1 under -58 false Medic",
    "spreadplayers 8 8 1000 1 under -58 false @a",
    "spreadplayers 8 8 0 1 under -58 true Medic",
];
const SPREAD_SUGGESTIONS: &[&str] = &[
    "/spreadplayers ",
    "/spreadplayers 8 8 1 1 ",
    "/spreadplayers 8 8 1 1 under 0 ",
    "/spreadplayers 8 8 1 1 t",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), "spreadplayers", spread)
}

fn spread(party: &mut Party<'_>) {
    party.join(OPERATOR);
    party.session(OPERATOR).transcript.confirm_teleports = true;
    party.step(OPERATOR, "shortens view", &[short_view()]);
    for line in TEAMS {
        command(party, OPERATOR, &[line]);
    }
    silence(party, OPERATOR);
    creep(party, OPERATOR, &OPERATOR_STOPS);
    party.join(MEDIC);
    party.session(MEDIC).transcript.confirm_teleports = true;
    party.step(MEDIC, "shortens view", &[short_view()]);
    creep(party, MEDIC, &WATCHER_STOPS);
    silence(party, MEDIC);
    command(party, OPERATOR, &["gamemode spectator @a"]);
    for line in ERRORS.iter().chain(PILLARS).chain(SPREADS) {
        command(party, OPERATOR, &[line]);
    }
    party.leave(MEDIC);
    suggest(party.session(OPERATOR), SPREAD_SUGGESTIONS);
}

fn silence(party: &mut Party<'_>, player: &str) {
    for attribute in QUIET {
        command(
            party,
            OPERATOR,
            &[&format!("attribute {player} {attribute} base set 0")],
        );
    }
}
