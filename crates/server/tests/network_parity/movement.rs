use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play::{self, MovePlayer};

use super::join::Session;
use super::scenario::{Script, compare_scenarios};
use super::waits::STEP;

pub const WALKER: &str = "Walker";
pub const FLOATER: &str = "Floater";
pub const BROKEN: &str = "Broken";
const RESEND_WAIT: Duration = Duration::from_millis(1600);
const KICK_WAIT: Duration = Duration::from_millis(6000);
const STRIDE: f64 = -4.0;
const STRIDES: u32 = 4;
const TOO_FAR: f64 = -40.0;
const HOVER: f64 = 5.0;

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    let scenarios: [(&str, Script); 3] = [(WALKER, walk), (FLOATER, float), (BROKEN, broken)];
    compare_scenarios((vanilla, None), (ours, None), "movement", &scenarios)
}

fn position(session: &Session) -> [f64; 3] {
    let (_, position) = session
        .transcript
        .teleport
        .as_ref()
        .expect("joining teleports the player");
    [position.x, position.y, position.z]
}

fn at(position: [f64; 3], on_ground: bool) -> Vec<u8> {
    play::move_player(&MovePlayer {
        position: Some(position),
        rotation: None,
        on_ground,
        horizontal_collision: false,
    })
}

fn accept(session: &Session) -> Vec<u8> {
    let (id, position) = session
        .transcript
        .teleport
        .as_ref()
        .expect("a teleport arrived");
    play::accept_teleportation(*id, position)
}

fn walk(session: &mut Session) {
    let [x, y, z] = position(session);
    for stride in 1..=STRIDES {
        let target = [x + STRIDE * f64::from(stride), y, z];
        session.step("walk", &[at(target, true), play::client_tick_end()], STEP);
    }
    let here = [x + STRIDE * f64::from(STRIDES), y, z];
    let far = [here[0] + TOO_FAR, y, z];
    session.step("too fast", &[at(far, true), play::client_tick_end()], STEP);
    session.step("wait", &[], RESEND_WAIT);
    session.step(
        "move while awaiting",
        &[at(here, true), play::client_tick_end()],
        STEP,
    );
    let accepted = accept(session);
    session.step("accept", &[accepted, play::client_tick_end()], STEP);
    let inside = [here[0], y - 1.0, z];
    session.step(
        "into the ground",
        &[at(inside, true), play::client_tick_end()],
        STEP,
    );
    let accepted = accept(session);
    session.step("accept", &[accepted, play::client_tick_end()], STEP);
    session.step("two positions", &[at(here, true), at(here, true)], STEP);
}

fn float(session: &mut Session) {
    let [x, y, z] = position(session);
    let above = [x, y + HOVER, z];
    let rise = [at(above, false), play::client_tick_end()];
    let hover = [at(above, false), play::client_tick_end()];
    session.step("rise and hover", &[rise, hover].concat(), KICK_WAIT);
}

fn broken(session: &mut Session) {
    let [_, y, z] = position(session);
    session.step(
        "not a number",
        &[at([f64::NAN, y, z], true), play::client_tick_end()],
        STEP,
    );
}
