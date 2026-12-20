use std::net::SocketAddr;

use super::commands::run;
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

pub const GROUP: &str = "alias-clash";

const PLACED: &[&str] = &[
    "place structure clash:twice 40 -50 40",
    "place structure clash:twice",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios((vanilla, None), (ours, None), GROUP, &[(OPERATOR, place)])
}

fn place(session: &mut Session) {
    run(session, PLACED);
}
