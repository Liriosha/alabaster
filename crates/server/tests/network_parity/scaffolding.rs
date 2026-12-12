use std::net::SocketAddr;

use super::commands::{resave_chunks, run, step_ticks};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

const SETUP: &[&str] = &["gamerule random_tick_speed 0", "gamerule block_drops false"];

const SCAFFOLDS: &[&str] = &[
    "setblock 64 -60 20 scaffolding",
    "setblock 64 -59 20 scaffolding",
    "setblock 65 -59 20 scaffolding",
    "setblock 66 -59 20 scaffolding",
    "setblock 67 -59 20 scaffolding",
    "setblock 66 -60 21 stone",
    "setblock 66 -59 21 scaffolding[waterlogged=true]",
    "setblock 64 -60 20 air",
    "setblock 66 -60 21 air",
    "setblock 70 -57 20 scaffolding",
];

const SPELEOTHEMS: &[&str] = &[
    "setblock 64 -60 24 pointed_dripstone",
    "setblock 64 -59 24 pointed_dripstone",
    "setblock 64 -58 24 pointed_dripstone",
    "setblock 64 -56 24 stone",
    "setblock 64 -57 24 pointed_dripstone[vertical_direction=down]",
    "setblock 64 -57 24 pointed_dripstone[vertical_direction=down,thickness=tip_merge]",
    "setblock 64 -58 24 pointed_dripstone[thickness=tip_merge]",
    "setblock 66 -61 24 stone",
    "setblock 66 -60 24 pointed_dripstone",
    "setblock 66 -59 24 pointed_dripstone",
    "setblock 66 -61 24 air",
];

const SETTLING_TICKS: u64 = 10;
const RESAVED: &[&str] = &["75 -60 8"];
const FROZEN: &[&str] = &[
    "setblock 70 -57 24 stone",
    "setblock 70 -58 24 pointed_dripstone[vertical_direction=down]",
    "setblock 70 -59 24 pointed_dripstone[vertical_direction=down]",
    "setblock 70 -57 24 air",
    "setblock 72 -60 24 scaffolding",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "scaffolding",
        &[(OPERATOR, build)],
    )
}

fn build(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    run(session, SETUP);
    run(session, SCAFFOLDS);
    run(session, SPELEOTHEMS);
    run(session, &["tick freeze"]);
    step_ticks(session, SETTLING_TICKS);
    run(session, FROZEN);
    resave_chunks(session, RESAVED);
}
