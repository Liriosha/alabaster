use std::net::SocketAddr;
use std::path::Path;
use std::time::Duration;

use calcite_protocol::play;

use super::join::join;
use super::pair::{Mode, Pair, Reference, Setup};
use super::players::OPERATOR;
use super::services::MojangKey;

pub const FLAT: &str = "speed-flat";
pub const NOISE: &str = "speed-noise";
pub const VIEW_DISTANCE: u8 = 10;
const QUIET: Duration = Duration::from_secs(5);
const SETTLE: Duration = Duration::from_secs(2);
const DESTINATIONS: [(i32, i32); 3] = [(20_000, 20_000), (-20_000, 20_000), (20_000, -20_000)];

pub struct Measured {
    pub chunks: usize,
    pub seconds: f64,
}

pub fn measure_pair(name: &str, world: &Path, key: &MojangKey) -> Vec<(&'static str, Measured)> {
    let setup = Setup {
        mode: Mode::Offline,
        world,
        saved_players: &[],
        whitelisted: &[OPERATOR],
        key,
    };
    let pair = Pair::start(name, &setup, Reference::Live);
    let results = vec![
        ("vanilla", measure(pair.vanilla.address)),
        ("ours", measure(pair.ours.address)),
    ];
    drop(pair);
    results
}

fn measure(address: SocketAddr) -> Measured {
    let mut session = join((address, None), OPERATOR);
    session.transcript.confirm_teleports = true;
    session.until_chunks_settle("flies", &[play::chat_command("gamemode creative")], SETTLE);
    session.until_chunks_settle("takes off", &[play::player_abilities_request(true)], SETTLE);
    let mut chunks = 0;
    let mut seconds = 0.0;
    for (x, z) in DESTINATIONS {
        let before = session.transcript.chunks.len();
        let took = session.until_chunks_settle(
            "travels",
            &[play::chat_command(&format!("tp @s {x} 260 {z}"))],
            QUIET,
        );
        seconds += took.as_secs_f64();
        chunks += session.transcript.chunks.len() - before;
    }
    Measured { chunks, seconds }
}
