use std::net::SocketAddr;
use std::time::Duration;

use super::commands::run;
use super::join::Session;
use super::pair::Pair;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

pub const GROUP: &str = "far-structures";
pub const VIEW_DISTANCE: u8 = 2;
const CONSOLE: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule spectators_generate_chunks false",
    "defaultgamemode spectator",
    "setworldspawn 136 200 -56",
    "tick freeze",
    "forceload add 97 -83",
];
const CORRIDOR_LOADED: &str = "execute if loaded 97 0 -83";
const PASSED: &str = "Test passed";
const SETTLE: Duration = Duration::from_secs(2);
const UNFORCES: &[&str] = &["forceload remove all"];
const EXPIRES_THE_SPAWN_TICKET: &[&str] = &["tick step 25"];
const FORCES_THE_CORRIDOR: &[&str] = &["forceload add 97 -83"];
const CORRIDOR: &[&str] = &[
    r#"execute positioned 97 -49 -83 if predicate {type:"minecraft:location_check",predicate:{structures:"minecraft:mineshaft"}}"#,
    r#"execute positioned 97 -40 -83 if predicate {type:"minecraft:location_check",predicate:{structures:"minecraft:mineshaft"}}"#,
    r#"execute positioned 97 -49 -83 if predicate {type:"minecraft:location_check",predicate:{structures:"minecraft:village_plains"}}"#,
];

pub fn set_up(pair: &mut Pair) {
    pair.run_console_answered(CONSOLE);
    pair.run_console_until(CORRIDOR_LOADED, PASSED);
}

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        GROUP,
        &[(OPERATOR, corridor)],
    )
}

fn corridor(session: &mut Session) {
    run(session, UNFORCES);
    session.step("lets the levels update", &[], SETTLE);
    run(session, EXPIRES_THE_SPAWN_TICKET);
    session.step("lets the chunks unload", &[], SETTLE);
    run(session, FORCES_THE_CORRIDOR);
    session.step("loads the corridor's chunk", &[], SETTLE);
    run(session, CORRIDOR);
}
