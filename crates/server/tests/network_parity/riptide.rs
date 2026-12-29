use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play::{self, ItemAction, MovePlayer};

use super::interaction::{MAIN_HAND, Sequence, single};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

const STAND: [f64; 3] = [0.5625, -60.0, 0.5625];
const SHORE: &str = "tp @s -3.4375 -60 0.5625 -90 0";
const SETTLE: Duration = Duration::from_millis(1500);
const EAST: [f32; 2] = [-90.0, 0.0];
const SCENE: &[&str] = &[
    "gamerule natural_health_regeneration false",
    "tp @s 0.5625 -60 0.5625 -90 0",
    "fill -6 -61 -6 14 -61 6 stone",
    "fill -2 -60 -2 6 -60 2 water",
    r#"summon cow 3.5 -60 0.5 {NoAI:1b,Silent:1b,DeathLootTable:"minecraft:empty"}"#,
    r#"item replace entity @s weapon.mainhand with trident[enchantments={"minecraft:riptide":1}]"#,
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "riptide",
        &[(OPERATOR, spin), (OPERATOR, wade)],
    )
}

fn wade(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    for command in SCENE.iter().chain([&SHORE]) {
        session.step(
            &format!("/{command}"),
            &[play::chat_command(command)],
            SETTLE,
        );
    }
    let wade = MovePlayer {
        position: Some(STAND),
        rotation: None,
        on_ground: true,
        horizontal_collision: false,
    };
    session.step(
        "wades into the water",
        &[play::move_player(&wade), play::client_tick_end()],
        SETTLE,
    );
    let hand = Sequence::default();
    session.step(
        "raises the riptide trident in the water",
        &[hand.use_item(MAIN_HAND, EAST)],
        SETTLE,
    );
    session.step(
        "lets go and spins",
        &[single(ItemAction::ReleaseUseItem)],
        SETTLE,
    );
}

fn spin(session: &mut Session) {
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
        "stands still in the water",
        &[play::move_player(&stand), play::client_tick_end()],
        SETTLE,
    );
    let hand = Sequence::default();
    session.step(
        "raises the riptide trident",
        &[hand.use_item(MAIN_HAND, EAST)],
        SETTLE,
    );
    session.step(
        "lets go and spins into the cow",
        &[single(ItemAction::ReleaseUseItem)],
        SETTLE,
    );
    session.step(
        "raises it again and lets go at once",
        &[
            hand.use_item(MAIN_HAND, EAST),
            single(ItemAction::ReleaseUseItem),
        ],
        SETTLE,
    );
    session.step(
        "kills the cow",
        &[play::chat_command("kill @e[type=!player]")],
        SETTLE,
    );
    session.step(
        "drains the water",
        &[play::chat_command("fill -2 -60 -2 6 -60 2 air")],
        SETTLE,
    );
    session.step(
        "lands on the drained floor",
        &[play::move_player(&stand), play::client_tick_end()],
        SETTLE,
    );
    session.step(
        "can't raise it out of the water",
        &[hand.use_item(MAIN_HAND, EAST)],
        SETTLE,
    );
}
