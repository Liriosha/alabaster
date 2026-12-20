use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play;

use super::commands::run;
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

const SETTLE: Duration = Duration::from_millis(1500);

const SETUP: &[&str] = &["gamerule random_tick_speed 0", "gamerule block_drops false"];

const SOAKING: &[&str] = &[
    "fill 63 -61 6 69 -60 12 stone",
    "fill 64 -60 7 68 -60 11 water",
    "setblock 65 -60 8 oak_slab[waterlogged=true]",
    "setblock 66 -60 10 seagrass",
    "setblock 66 -59 9 sponge",
    "setblock 72 -60 8 sponge",
    "setblock 73 -60 8 water",
    "setblock 76 -60 8 wet_sponge",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "sponges",
        &[(OPERATOR, soak)],
    )
}

fn soak(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    run(session, SETUP);
    for command in SOAKING {
        session.step(
            &format!("/{command}"),
            &[play::chat_command(command)],
            SETTLE,
        );
    }
}
