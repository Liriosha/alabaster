use std::net::SocketAddr;

use super::commands::{run, suggest};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

const DIALOG_COMMANDS: &[&str] = &[
    "dialog show @s minecraft:server_links",
    "dialog show @s quick_actions",
    "dialog show @a custom_options",
    "dialog show @s nope",
    "dialog show @s 5",
    "dialog show Nobody server_links",
    "dialog show @s",
    "dialog clear @s",
    "dialog clear @a",
    "dialog clear Nobody",
    "dialog clear @s extra",
];
const DIALOG_SUGGESTIONS: &[&str] = &[
    "/dialog ",
    "/dialog show @s ",
    "/dialog show @s minecraft:q",
    "/dialog clear ",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "dialog",
        &[(OPERATOR, dialog)],
    )
}

fn dialog(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    run(session, DIALOG_COMMANDS);
    suggest(session, DIALOG_SUGGESTIONS);
}
