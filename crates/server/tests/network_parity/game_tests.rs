use std::net::SocketAddr;
use std::time::Duration;

use super::commands::{run, suggest};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

pub const GROUP: &str = "game-tests";
pub const CONSOLE: &[&str] = &[
    "test locate *",
    "test clearall",
    "test runthese",
    "test pos",
];

const EMPTY: &[&str] = &[
    "tp @s 8.5 -60 8.5 0 0",
    "test runthese",
    "test runclosest",
    "test runthat",
    "test runfailed",
    "test runfailed true 2",
    "test resetclosest",
    "test resetthese",
    "test resetthat",
    "test clearall",
    "test clearall 5000",
    "test clearthese",
    "test clearthat",
    "test stop",
    "test pos",
    "test locate always_pass",
    "test locate nope",
    "test locate *:nope",
    "test create big 49",
    "test create big 5 5 49",
];
const MISSING: &[&str] = &[
    "test create nope:missing 3",
    "test pos",
    "test pos here",
    "test runthese",
    "test runclosest",
    "test runthat",
    "test resetclosest",
    "test resetthat",
    "test locate *",
];
const LOCATED: &[&str] = &[
    "setblock 20 -60 8 test_instance_block{data:{test:\"minecraft:always_pass\",size:[I;2,3,4],rotation:\"clockwise_90\",ignore_entities:0b,status:\"cleared\"}}",
    "setblock 8 -60 -12 test_instance_block{data:{size:[I;1,1,1],rotation:\"none\",ignore_entities:0b,status:\"cleared\"}}",
    "test locate always_pass",
    "test locate minecraft:always_*",
    "test locate a?ways_pass",
    "test locate *",
    "test clearthat",
    "test pos",
    "test clearall 2",
    "test clearall",
    "test clearall",
    "test locate *",
    "tp @s 8.5 -60 8.5 90 0",
    "test create minecraft:fresh 2 3 4",
    "test clearthese",
];
const FAR: &[&str] = &[
    "forceload add 200 8",
    "setblock 200 -60 8 test_instance_block{data:{test:\"minecraft:always_pass\",size:[I;1,1,1],rotation:\"none\",ignore_entities:0b,status:\"cleared\"}}",
    "forceload remove 200 8",
];
const FAR_LOCATED: &[&str] = &["test locate always_pass"];
const FAR_CLEARED: &[&str] = &["test clearall", "test locate always_pass"];
const UNLOADING: Duration = Duration::from_millis(4000);
const SUGGESTIONS: &[&str] = &[
    "/test ",
    "/test run ",
    "/test locate a",
    "/test locate minecraft:",
    "/test verify ",
    "/test runmultiple al",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        GROUP,
        &[(OPERATOR, game_tests)],
    )
}

fn game_tests(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    run(session, EMPTY);
    run(session, MISSING);
    run(session, LOCATED);
    run(session, FAR);
    session.step("waits for the far chunk to unload", &[], UNLOADING);
    run(session, FAR_LOCATED);
    session.step("waits for the far chunk to unload again", &[], UNLOADING);
    run(session, FAR_CLEARED);
    suggest(session, SUGGESTIONS);
}
