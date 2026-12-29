use std::net::SocketAddr;
use std::thread;

use super::join::{Transcript, compare_transcripts, join};
use super::tape::on_vanilla;
use super::waits::STEP;

pub const GROUP: &str = "broken-stats";
const PLAYERS: [&str; 7] = [
    "Unfinished",
    "Malformed",
    "Oddstats",
    "Emptystats",
    "Liststats",
    "Wrongstats",
    "Nullstats",
];
pub const FILES: &[(&str, &str)] = &[
    (
        "world/players/stats/5549ec1e-5c87-3f73-a891-94a855ceb685.json",
        "{\"stats\":{\"minecraft:custom\":{\"minecraft:jump\":",
    ),
    (
        "world/players/stats/7de74d63-222b-3b77-bcf6-0f5e9b704072.json",
        "{\"stats\":{\"minecraft:custom\":{\"minecraft:jump\":3,}},\"DataVersion\":5023}",
    ),
    (
        "world/players/stats/6be3e4ec-8fdc-33fc-adc1-d26893c6ed15.json",
        concat!(
            "{\"stats\":{\"minecraft:custom\":{\"minecraft:jump\":\"x\",\"minecraft:nope\":1,\"minecraft:deaths\":2.9,",
            "\"minecraft:leave_game\":true,\"minecraft:drop\":7,\"minecraft:nada\":null,\"minecraft:play_time\":12345678901},\"Bad:Type\":{},\"minecraft:what\":{\"a\":1},\"minecraft:mined\":[],",
            "\"minecraft:used\":{\"minecraft:stone\":4,\"Bad Name\":1}},\"DataVersion\":5023}"
        ),
    ),
    (
        "world/players/stats/d81b17eb-0c35-32af-81ca-b08ac66ba87f.json",
        "",
    ),
    (
        "world/players/stats/e76c3db9-d9d0-3258-ab40-21a7fb935915.json",
        "[1,2]",
    ),
    (
        "world/players/stats/ee0785ca-48ba-3917-8bf5-1332f4ec4159.json",
        "{\"stats\":[3],\"DataVersion\":5023}",
    ),
    (
        "world/players/stats/e1d59f1b-f79a-31d2-9489-4d1edfc5d763.json",
        "{\"stats\":null,\"DataVersion\":5023}",
    ),
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    let (vanilla, ours) = thread::scope(|scope| {
        let vanilla = scope.spawn(|| on_vanilla(vanilla, GROUP, || visit(vanilla)));
        let ours = visit(ours);
        (vanilla.join().expect("vanilla sessions"), ours)
    });
    PLAYERS
        .iter()
        .zip(vanilla.iter().zip(&ours))
        .flat_map(|(name, (theirs, mine))| compare_transcripts(name, theirs, mine))
        .collect()
}

fn visit(address: SocketAddr) -> Vec<Transcript> {
    PLAYERS
        .iter()
        .map(|name| {
            let mut session = join((address, None), name);
            session.step("after joining", &[], STEP);
            session.transcript
        })
        .collect()
}
