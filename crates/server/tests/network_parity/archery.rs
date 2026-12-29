use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play::{self, ItemAction, MovePlayer};

use super::interaction::{MAIN_HAND, Sequence, single};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

const STAND: [f64; 3] = [0.5625, -60.0, 0.5625];
const SETTLE: Duration = Duration::from_millis(1500);
const DOWN: [f32; 2] = [-90.0, 90.0];
const SCENE: &[&str] = &[
    "gamerule natural_health_regeneration false",
    "tp @s 0.5625 -60 0.5625 -90 0",
    "fill -6 -61 -6 14 -61 6 stone",
    "fill 12 -60 -6 12 -56 6 stone",
    r#"summon pig 6.5 -60 0.5 {NoAI:1b,Silent:1b,UUID:[I;1,2,3,4]}"#,
    r#"summon pig 6.5 -60 4.5 {NoAI:1b,Silent:1b,UUID:[I;1,2,3,5]}"#,
    r#"summon pig 5.5 -60 2.5 {NoAI:1b,Silent:1b,UUID:[I;1,2,3,6],DeathLootTable:"minecraft:empty"}"#,
    r#"summon pig 7.5 -60 2.5 {NoAI:1b,Silent:1b,UUID:[I;1,2,3,7],DeathLootTable:"minecraft:empty"}"#,
    "item replace entity @s weapon.mainhand with bow",
    "item replace entity @s hotbar.1 with arrow 3",
    r#"setblock -3 -60 -3 dispenser[facing=down]{Items:[{Slot:0b,id:"minecraft:arrow",count:1}]}"#,
    r#"setblock -3 -60 -2 dispenser[facing=down]{Items:[{Slot:4b,id:"minecraft:tipped_arrow",count:1,components:{"minecraft:potion_contents":{potion:"minecraft:poison"}}}]}"#,
    r#"setblock -3 -60 -1 dispenser[facing=down]{Items:[{Slot:8b,id:"minecraft:spectral_arrow",count:1}]}"#,
];
const DISPENSES: &[(&str, &str)] = &[
    (
        "a dispenser shoots an arrow into the floor",
        "setblock -4 -60 -3 redstone_block",
    ),
    (
        "a dispenser shoots a tipped arrow into the floor",
        "setblock -4 -60 -2 redstone_block",
    ),
    (
        "a dispenser shoots a spectral arrow into the floor",
        "setblock -4 -60 -1 redstone_block",
    ),
    (
        "walks over and picks the dispensed arrows up",
        "tp @s -1.5 -60 -1.5",
    ),
];
const SHOTS: &[(&str, &str)] = &[
    (
        "an arrow hits a pig",
        r#"summon arrow 3.5 -59.5 0.5 {Motion:[1.0d,0.0d,0.0d],pickup:1b}"#,
    ),
    (
        "an arrow from a Power and Punch bow hits it",
        r#"summon arrow 3.5 -59.5 0.5 {Motion:[1.0d,0.0d,0.0d],weapon:{id:"minecraft:bow",components:{"minecraft:enchantments":{"minecraft:power":3,"minecraft:punch":2}}}}"#,
    ),
    (
        "a spectral arrow makes the other pig glow",
        r#"summon spectral_arrow 3.5 -59.5 4.5 {Motion:[1.0d,0.0d,0.0d]}"#,
    ),
    (
        "a tipped arrow poisons it",
        r#"summon arrow 3.5 -59.5 4.5 {Motion:[1.0d,0.0d,0.0d],item:{id:"minecraft:tipped_arrow",components:{"minecraft:potion_contents":{potion:"minecraft:poison"}}}}"#,
    ),
    (
        "a piercing arrow passes through two pigs into the wall",
        r#"summon arrow 3.5 -59.5 2.5 {Motion:[1.0d,0.0d,0.0d],PierceLevel:1b}"#,
    ),
    (
        "an arrow sticks in the wall",
        r#"summon arrow 9.5 -58.5 -3.5 {Motion:[1.0d,0.1d,0.0d],pickup:1b}"#,
    ),
    ("turns creative", "gamemode creative"),
    (
        "a burning arrow bounces off the creative operator without setting it alight",
        r#"summon arrow 0.5 -59.5 -3.5 {Motion:[0.0d,0.0d,1.0d],Fire:200s}"#,
    ),
    ("turns back to survival", "gamemode survival"),
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "archery",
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
        "draws the bow at its feet",
        &[hand.use_item(MAIN_HAND, DOWN)],
        SETTLE,
    );
    session.step(
        "looses the arrow and picks it up",
        &[single(ItemAction::ReleaseUseItem)],
        SETTLE,
    );
    session.step("draws again", &[hand.use_item(MAIN_HAND, DOWN)], SETTLE);
    session.step(
        "releases at once, too weak to shoot",
        &[single(ItemAction::ReleaseUseItem)],
        SETTLE,
    );
    for (label, command) in SHOTS {
        session.step(label, &[play::chat_command(command)], SETTLE);
    }
    for (label, command) in DISPENSES {
        session.step(label, &[play::chat_command(command)], SETTLE);
    }
    session.step(
        "kills the pigs and the stuck arrow",
        &[play::chat_command("kill @e[type=!player]")],
        SETTLE,
    );
}
