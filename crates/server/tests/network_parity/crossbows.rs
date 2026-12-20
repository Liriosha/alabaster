use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play::{self, ItemAction, MovePlayer};

use super::interaction::{MAIN_HAND, Sequence, single};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

const STAND: [f64; 3] = [0.5625, -60.0, 0.5625];
const SETTLE: Duration = Duration::from_millis(1500);
const CHARGE: Duration = Duration::from_millis(2500);
const DOWN: [f32; 2] = [-90.0, 90.0];
const SCENE: &[&str] = &[
    "gamerule natural_health_regeneration false",
    "tp @s 0.5625 -60 0.5625 -90 0",
    "fill -6 -61 -6 14 -61 6 stone",
    "item replace entity @s weapon.mainhand with crossbow",
    "item replace entity @s hotbar.1 with arrow 4",
    r#"item replace entity @s hotbar.2 with crossbow[enchantments={"minecraft:multishot":1}]"#,
    r#"item replace entity @s hotbar.4 with crossbow[enchantments={"minecraft:quick_charge":3}]"#,
    r#"item replace entity @s hotbar.3 with crossbow[charged_projectiles=[{id:"minecraft:spectral_arrow"}]]"#,
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "crossbows",
        &[(OPERATOR, shoot)],
    )
}

fn shoot(session: &mut Session) {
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
        "starts loading the crossbow",
        &[hand.use_item(MAIN_HAND, DOWN)],
        CHARGE,
    );
    session.step(
        "lets go of the loaded crossbow",
        &[single(ItemAction::ReleaseUseItem)],
        SETTLE,
    );
    session.step(
        "shoots it at its feet and picks the arrow up",
        &[hand.use_item(MAIN_HAND, DOWN)],
        SETTLE,
    );
    session.step(
        "starts loading again and lets go at once",
        &[
            hand.use_item(MAIN_HAND, DOWN),
            single(ItemAction::ReleaseUseItem),
        ],
        SETTLE,
    );
    session.step(
        "takes the multishot crossbow",
        &[play::set_carried_item(2)],
        SETTLE,
    );
    session.step(
        "loads three arrows",
        &[hand.use_item(MAIN_HAND, DOWN)],
        CHARGE,
    );
    session.step(
        "lets go of it",
        &[single(ItemAction::ReleaseUseItem)],
        SETTLE,
    );
    session.step(
        "shoots three arrows at its feet",
        &[hand.use_item(MAIN_HAND, DOWN)],
        SETTLE,
    );
    session.step(
        "takes a crossbow loaded with a spectral arrow",
        &[play::set_carried_item(3)],
        SETTLE,
    );
    session.step(
        "shoots it at its feet",
        &[hand.use_item(MAIN_HAND, DOWN)],
        SETTLE,
    );
    session.step(
        "takes the quick charge crossbow",
        &[play::set_carried_item(4)],
        SETTLE,
    );
    session.step(
        "loads it quickly",
        &[hand.use_item(MAIN_HAND, DOWN)],
        SETTLE,
    );
    session.step(
        "lets go of the quick one",
        &[single(ItemAction::ReleaseUseItem)],
        SETTLE,
    );
    session.step(
        "shoots the quick one at its feet",
        &[hand.use_item(MAIN_HAND, DOWN)],
        SETTLE,
    );
    session.step(
        "kills the arrows left on the floor",
        &[play::chat_command("kill @e[type=!player]")],
        SETTLE,
    );
}
