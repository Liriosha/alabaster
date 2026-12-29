use std::net::SocketAddr;

use calcite_protocol::play::{self, InteractRequest};

use super::commands;
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scattered_scenarios;
use super::spawned::last_spawned;
use super::waits::STEP;

const ARMOR_STAND: &str = "minecraft:armor_stand";
const SHOWN: usize = 4;

const SCRIPT: &[&str] = &[
    "gamerule random_tick_speed 0",
    "tp @s 0.5 -60 0.5 180 0",
    r#"summon minecraft:armor_stand 2.5 -60 2.5 {NoGravity:1b,Silent:1b,Tags:["hidden"],UUID:[I;7,7,7,1]}"#,
    "execute if entity @e[tag=hidden]",
    "tp @e[tag=hidden] 200.5 -60 8.5",
    "execute if entity @e[tag=hidden]",
    "kill @e[tag=hidden]",
    "data get entity 00000007-0000-0007-0000-000700000001 Pos",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scattered_scenarios(
        (vanilla, None),
        (ours, None),
        "hidden_sections",
        &[(OPERATOR, hide)],
    )
}

fn hide(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    for command in &SCRIPT[..SHOWN] {
        commands::run(session, &[command]);
    }
    let stand = last_spawned(session, ARMOR_STAND);
    commands::run(session, &[SCRIPT[SHOWN]]);
    let reach = play::interact(&InteractRequest {
        entity: stand,
        hand: 0,
        location: [0.0, 0.5, 0.0],
        secondary: false,
    });
    session.step(
        "hits and uses the hidden stand by its id",
        &[play::attack(stand), reach],
        STEP,
    );
    for command in &SCRIPT[SHOWN + 1..] {
        commands::run(session, &[command]);
    }
}
