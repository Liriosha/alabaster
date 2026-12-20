use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play::{self, MovePlayer};

use super::interaction::{MAIN_HAND, Sequence};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

const STAND: [f64; 3] = [0.5, -60.0, 0.5];
const SETTLE: Duration = Duration::from_millis(1500);
const FLIGHT: Duration = Duration::from_millis(2500);
const LONG_FLIGHT: Duration = Duration::from_millis(5000);
const KILL_PIG: &str = "kill @e[type=pig]";
const EAST: [f32; 2] = [-90.0, 0.0];
const AT_PIG: [f32; 2] = [-90.0, 12.0];
const HIGH: [f32; 2] = [-60.0, -40.0];
const SCENE: &[&str] = &[
    "tp @s 0.5 -60 0.5 -90 0",
    "fill 1 -61 -6 24 -61 6 stone",
    "fill 10 -60 -4 10 -56 4 stone",
    r#"summon pig 5.5 -60 0.5 {NoAI:1b,Silent:1b,attributes:[{id:"minecraft:knockback_resistance",base:1.0d}]}"#,
    "item replace entity @s weapon.mainhand with snowball 16",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "throwing",
        &[(OPERATOR, throw_snowballs)],
    )
}

fn throw_snowballs(session: &mut Session) {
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
    let hand = Sequence::default();
    session.step(
        "throws a snowball at the pig",
        &[hand.use_item(MAIN_HAND, AT_PIG)],
        FLIGHT,
    );
    session.step(
        "throws a snowball over the pig at the wall",
        &[hand.use_item(MAIN_HAND, EAST)],
        FLIGHT,
    );
    session.step(
        "throws a snowball high over the wall",
        &[hand.use_item(MAIN_HAND, HIGH)],
        LONG_FLIGHT,
    );
    session.step("kills the pig", &[play::chat_command(KILL_PIG)], FLIGHT);
    for command in POOLS {
        session.step(
            &format!("/{command}"),
            &[play::chat_command(command)],
            SETTLE,
        );
    }
    session.step(
        "summons a snowball in a bubble column",
        &[play::chat_command(BUBBLING)],
        FLIGHT,
    );
    session.step(
        "clears the snowballs",
        &[play::chat_command("kill @e[type=snowball]")],
        SETTLE,
    );
}

const POOLS: &[&str] = &[
    "kill @e[type=item]",
    "setblock -3 -61 0 magma_block",
    "fill -4 -60 -1 -2 -58 1 glass",
    "fill -3 -60 0 -3 -58 0 water",
];
const BUBBLING: &str = "summon snowball -2.5 -58.5 0.5 {Motion:[0.0d,0.0d,0.0d]}";
