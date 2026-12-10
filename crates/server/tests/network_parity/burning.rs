use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play::{self, MovePlayer};

use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

const STAND: [f64; 3] = [0.5625, -60.0, 0.5625];
const SETTLE: Duration = Duration::from_millis(1500);
const BURN: Duration = Duration::from_millis(8000);
const SCENE: &[&str] = &[
    "gamerule natural_health_regeneration false",
    "tp @s 0.5625 -60 0.5625 -90 0",
    "fill -6 -61 -6 14 -61 6 stone",
    r#"summon pig 6.5 -60 0.5 {NoAI:1b,Silent:1b,DeathLootTable:"minecraft:empty"}"#,
    r#"summon pig 6.5 -60 3.5 {NoAI:1b,Silent:1b,Health:6.0f,DeathLootTable:"minecraft:empty"}"#,
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "burning",
        &[(OPERATOR, burn)],
    )
}

fn burn(session: &mut Session) {
    session.transcript.confirm_teleports = true;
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
    let arrow = r#"summon arrow 3.5 -59.5 0.5 {Motion:[1.0d,0.0d,0.0d],Fire:100s}"#;
    session.step(
        "a burning arrow hits the pig",
        &[play::chat_command(arrow)],
        BURN,
    );
    let second = r#"summon arrow 3.5 -59.5 3.5 {Motion:[1.0d,0.0d,0.0d],Fire:100s}"#;
    session.step(
        "a burning arrow hits the weakened pig, which burns to death",
        &[play::chat_command(second)],
        BURN,
    );
    session.step(
        "kills the rest",
        &[play::chat_command("kill @e[type=!player]")],
        SETTLE,
    );
}
