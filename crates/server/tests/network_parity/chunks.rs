use std::net::SocketAddr;

use super::party::{Party, compare_parties};
use super::sight::{moving, short_view};

pub const ROVER: &str = "Rover";
pub const VIEW_DISTANCE: u8 = 3;
const GROUND: f64 = -60.0;
const CENTER: f64 = 8.5;
const STRIDE: f64 = 8.0;
const CHUNK: f64 = 16.0;
const FARTHEST: i32 = 4;
const NEAREST: i32 = -5;

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), "chunks", travel)
}

fn travel(party: &mut Party<'_>) {
    party.join(ROVER);
    party.step(ROVER, "shortens view", &[short_view()]);
    party.record_chunk_order(ROVER, true);
    let mut at = [CENTER, CENTER];
    for axis in [0, 1] {
        for chunk in [FARTHEST, NEAREST, 0] {
            walk(party, &mut at, axis, CENTER + CHUNK * f64::from(chunk));
        }
    }
    walk(party, &mut at, 0, CENTER + CHUNK * f64::from(FARTHEST));
    party.leave(ROVER);
    party.join(ROVER);
    party.step(ROVER, "shortens view again", &[short_view()]);
}

fn walk(party: &mut Party<'_>, at: &mut [f64; 2], axis: usize, to: f64) {
    while at[axis] != to {
        let step = (to - at[axis]).clamp(-STRIDE, STRIDE);
        at[axis] += step;
        let [x, z] = *at;
        party.step(
            ROVER,
            &format!("walks to {x} {z}"),
            &moving(Some([x, GROUND, z]), None, false),
        );
    }
}
