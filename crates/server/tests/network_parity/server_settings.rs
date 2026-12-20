use std::net::SocketAddr;
use std::thread;
use std::time::Duration;

use super::igniting::STOKER;
use super::join::{Session, Transcript, compare_transcripts, join};
use super::pair::management_port;
use super::players::OPERATOR;
use super::tape::on_vanilla;
use super::ws::Client;

pub const GROUP: &str = "server-settings";
const SECRET: &str = "ParitySecret0123456789abcdefABCDEFghijkl";
pub const PROPERTIES: &str = "management-server-enabled=true\nmanagement-server-tls-enabled=false\nmanagement-server-secret=ParitySecret0123456789abcdefABCDEFghijkl\nresource-pack=https://example.com/pack.zip\nresource-pack-sha1=not-a-sha1\nresource-pack-id=not-a-uuid\n";
const SETTLE: Duration = Duration::from_millis(2000);
const REPLY: &str = r#""id":"set""#;
const KICK: &str = r#"{"jsonrpc":"2.0","id":"kick","method":"minecraft:players/kick","params":[[{"player":{"name":"Stoker"},"message":{"literal":"bye"}}]]}"#;
const KICKED: &str = r#""id":"kick""#;
const SYNC: &str = r#"{"jsonrpc":"2.0","id":"sync","method":"minecraft:players"}"#;
const SYNCED: &str = r#""id":"sync""#;
const CHANGES: &[(&str, &str, &str)] = &[
    ("shrinks the view", "view_distance", "3"),
    ("clamps the view to two", "view_distance", "1"),
    ("keeps the clamped view", "view_distance", "2"),
    ("grows the view past the client's", "view_distance", "9"),
    ("shortens the simulation", "simulation_distance", "3"),
    ("keeps the simulation", "simulation_distance", "3"),
    (
        "changes the default game mode",
        "game_mode",
        "\"adventure\"",
    ),
    ("forces the game mode", "force_game_mode", "true"),
    ("changes the forced game mode", "game_mode", "\"spectator\""),
    ("stops forcing", "force_game_mode", "false"),
    ("changes the default again", "game_mode", "\"survival\""),
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    let (vanilla, ours) = thread::scope(|scope| {
        let vanilla =
            scope.spawn(|| on_vanilla(vanilla, &format!("scenarios {GROUP}"), || play(vanilla)));
        let ours = play(ours);
        (vanilla.join().expect("the vanilla session"), ours)
    });
    compare_transcripts(GROUP, &vanilla, &ours)
}

fn play(address: SocketAddr) -> Transcript {
    let mut session = join((address, None), OPERATOR);
    change_settings(&mut session, address);
    session.transcript
}

fn change_settings(session: &mut Session, address: SocketAddr) {
    session.transcript.confirm_teleports = true;
    let mut client = Client::open(management_port(address), SECRET);
    for (label, setting, value) in CHANGES {
        client.send(&format!(r#"{{"jsonrpc":"2.0","id":"set","method":"minecraft:serversettings/{setting}/set","params":[{value}]}}"#));
        client.until(REPLY);
        session.step(label, &[], SETTLE);
    }
    let stoker = join((address, None), STOKER);
    session.step("sees Stoker join", &[], SETTLE);
    client.send(KICK);
    let (before, reply) = client.until_with(KICKED);
    session.step("sees the management server kick Stoker", &[], SETTLE);
    client.send(SYNC);
    let after = client.until(SYNCED);
    session.transcript.note(format!(
        "management frames before the reply {:?}, the reply {reply}, after it {:?}",
        about_players(before),
        about_players(after)
    ));
    drop(stoker);
}

fn about_players(frames: Vec<String>) -> Vec<String> {
    frames
        .into_iter()
        .filter(|frame| frame.contains("notification/players/"))
        .collect()
}
