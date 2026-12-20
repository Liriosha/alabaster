use std::net::SocketAddr;

use super::commands::{resave_chunks, run, step_ticks};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

const RECHECK_TICKS: u64 = 20;
const RESAVED: &[&str] = &["75 -60 8"];
const SETUP: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule block_drops false",
    "tick freeze",
];

const WIRES: &[&str] = &[
    "setblock 63 -60 14 stone",
    "setblock 64 -60 14 tripwire_hook[facing=east]",
    "setblock 71 -60 14 stone",
    "setblock 70 -60 14 tripwire_hook[facing=west]",
    "fill 65 -60 14 69 -60 14 tripwire",
    "setblock 67 -60 14 air",
    "setblock 67 -60 14 tripwire",
    "setblock 66 -60 14 tripwire[disarmed=true]",
    "setblock 66 -60 14 tripwire",
    "setblock 65 -60 14 tripwire[powered=true]",
    "setblock 63 -60 14 air",
    "setblock 70 -60 16 tripwire_hook[facing=north] strict",
    "setblock 70 -60 17 tripwire",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "tripwires",
        &[(OPERATOR, string)],
    )
}

fn string(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    run(session, SETUP);
    run(session, WIRES);
    step_ticks(session, RECHECK_TICKS);
    resave_chunks(session, RESAVED);
}
