use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::Reader;
use calcite_protocol::play::{self, MovePlayer};

use super::join::Session;
use super::normalize::hex;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

const CENTER_BYTES: usize = 28;
const STAND: [f64; 3] = [15.5, -60.0, 0.5];
const SETTLE: Duration = Duration::from_millis(1500);
const SCENE: &[&str] = &[
    "gamerule natural_health_regeneration false",
    "tp @s 15.5 -60 0.5 90 0",
    "fill 2 -61 -12 22 -61 6 obsidian",
    "setblock 10 -60 -1 dirt",
    "setblock 10 -60 1 glass",
    r#"summon item 12.5 -60 2.5 {Item:{id:"minecraft:stick"},PickupDelay:32767s}"#,
    r#"summon item 9.5 -60 -0.5 {Item:{id:"minecraft:nether_star"},PickupDelay:32767s}"#,
    "summon experience_orb 11.5 -60 3.5 {Value:3s}",
];
const PRIMING: &[&str] = &[
    "summon tnt 11.5 -60 0.5 {fuse:30s}",
    "summon tnt 11.5 -60 -2.5 {fuse:70s}",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "explosions",
        &[(OPERATOR, blow_up)],
    )
}

pub fn masked_explode(packet: &[u8], mut reader: Reader) -> String {
    let fields = reader.rest();
    let (center, rest) = fields.split_at(CENTER_BYTES);
    let start = packet.len() - fields.len();
    format!(
        "explode {} {} count masked {}",
        hex(&packet[..start]),
        hex(center),
        hex(&rest[4..])
    )
}

fn blow_up(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    session.transcript.scattered_drops = true;
    for command in SCENE {
        session.step(
            &format!("/{command}"),
            &[play::chat_command(command)],
            SETTLE,
        );
    }
    let stand = MovePlayer {
        position: Some(STAND),
        rotation: None,
        on_ground: true,
        horizontal_collision: false,
    };
    session.step(
        "stands still",
        &[play::move_player(&stand), play::client_tick_end()],
        SETTLE,
    );
    let packets: Vec<Vec<u8>> = PRIMING
        .iter()
        .map(|line| play::chat_command(line))
        .collect();
    session.step("primes two tnt", &packets, SETTLE);
}
