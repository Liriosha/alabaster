use std::net::SocketAddr;

use super::commands::{run, step_ticks_at_once};
use super::interaction::Sequence;
use super::join::Session;
use super::placement::{SETUP, ground, hold, place};
use super::players::OPERATOR;
use super::scenario::compare_scenarios;
use super::waits::STEP;

const DETECTOR: [i32; 3] = [0, -60, 2];
const UPDATE_TICKS: u64 = 40;
const TIMES: [&str; 4] = ["6000", "12500", "13000", "23500"];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "daylight",
        &[(OPERATOR, read_daylight)],
    )
}

fn invert(session: &mut Session, hand: &Sequence) {
    session.step("inverts the detector", &[hand.place_on_top(DETECTOR)], STEP);
}

fn read_daylight(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    let hand = Sequence::default();
    run(session, SETUP);
    run(session, &["time set 6000", "tick freeze"]);
    place(session, &hand, "daylight_detector", ground(0, 2));
    place(session, &hand, "redstone_lamp", ground(1, 2));
    for time in TIMES {
        run(session, &[&format!("time set {time}")]);
        step_ticks_at_once(session, UPDATE_TICKS);
    }
    hold(session, "air");
    invert(session, &hand);
    run(session, &["time set 6000"]);
    step_ticks_at_once(session, UPDATE_TICKS);
    invert(session, &hand);
    step_ticks_at_once(session, UPDATE_TICKS);
    run(session, &["tick unfreeze", "fill 0 -60 2 1 -60 2 air"]);
}
