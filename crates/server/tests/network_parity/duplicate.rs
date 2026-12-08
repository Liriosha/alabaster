use std::net::SocketAddr;
use std::thread;

use super::join::{Transcript, compare_transcripts, join};
use super::tape::on_vanilla;
use super::waits::KICK;

pub const TWIN: &str = "Twin";

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    let (vanilla, ours) = thread::scope(|scope| {
        let vanilla = scope.spawn(|| on_vanilla(vanilla, "duplicate", || replace(vanilla)));
        let ours = replace(ours);
        (vanilla.join().expect("vanilla sessions"), ours)
    });
    let mut failures = compare_transcripts("duplicate login, first", &vanilla.0, &ours.0);
    failures.extend(compare_transcripts(
        "duplicate login, second",
        &vanilla.1,
        &ours.1,
    ));
    failures
}

fn replace(address: SocketAddr) -> (Transcript, Transcript) {
    let mut first = join((address, None), TWIN);
    let second = join((address, None), TWIN);
    first.step("after the second login", &[], KICK);
    (first.transcript, second.transcript)
}
