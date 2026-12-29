use std::net::SocketAddr;

use super::commands::{run, step_ticks_at_once};
use super::interaction::Sequence;
use super::join::Session;
use super::placement::{CLEAR, RESTORE, SETUP, ground, hold, place};
use super::players::OPERATOR;
use super::scenario::compare_scenarios;
use super::waits::STEP;

const SPAWNER_TICKS: u64 = 25;
const SPAWNER_TIMING: &str = "data merge block -2 -60 2 {MinSpawnDelay:30,MaxSpawnDelay:30}";
const POOL: &[&str] = &[
    "fill 0 -60 2 4 -56 6 prismarine",
    "fill 1 -59 3 3 -57 5 water",
];
const SPAWNER_CHECKS: &[&str] = &[
    "data get block -2 -60 2",
    "data get block -3 -60 4",
    "data get block -4 -60 1",
    "setblock -2 -60 2 air",
];

const HEART_LOGS: &[&str] = &[
    "setblock -1 -60 5 pale_oak_log",
    "setblock -1 -58 5 pale_oak_log",
];
const ROOTING: &[&str] = &[
    "setblock 1 -61 5 pale_oak_log",
    "setblock 1 -59 5 pale_oak_log",
];
const UPROOTING: u64 = 30;

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "entity-blocks",
        &[(OPERATOR, place_entity_blocks)],
    )
}

fn place_entity_blocks(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    let hand = Sequence::default();
    run(session, SETUP);
    run(session, &["tick freeze"]);
    place(session, &hand, "spawner", ground(-2, 2));
    run(session, &[SPAWNER_TIMING]);
    place(session, &hand, "test_instance_block", ground(-3, 4));
    place(session, &hand, "trial_spawner", ground(-4, 1));
    hold(session, "air");
    session.step(
        "uses the test instance block",
        &[hand.place_on_top([-3, -60, 4])],
        STEP,
    );
    step_ticks_at_once(session, SPAWNER_TICKS);
    run(session, SPAWNER_CHECKS);
    run(session, POOL);
    run(session, &["setblock 2 -58 4 conduit"]);
    step_ticks_at_once(session, 45);
    run(session, &["data get block 2 -58 4", CLEAR]);
    run(session, HEART_LOGS);
    place(session, &hand, "creaking_heart", [-1, -60, 5]);
    place(session, &hand, "creaking_heart", ground(1, 5));
    run(session, ROOTING);
    step_ticks_at_once(session, 2);
    run(session, &["setblock -1 -58 5 air"]);
    step_ticks_at_once(session, UPROOTING);
    run(
        session,
        &["data get block -1 -59 5", CLEAR, "tick unfreeze", RESTORE],
    );
}
