use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play::{self, MovePlayer};

use super::farm::{alone, commands};
use super::party::{Party, compare_parties};
use super::players::{OPERATOR, uuid_array};
use super::sight::punch;

const SETTLE: Duration = Duration::from_millis(1500);
const RECHARGE: Duration = Duration::from_millis(2500);
const DYING: Duration = Duration::from_millis(3500);
const GROUND: f64 = -60.0;
const START: [f64; 2] = [0.5, 0.5];
const SETUP: &[&str] = &[
    "gamemode survival",
    "difficulty easy",
    "gamerule advance_time false",
    "time set midnight",
    "gamerule mob_drops false",
    "gamerule natural_health_regeneration false",
];
const TARGETS: &[&str] = &[
    r#"summon zombie 2 -60 0 {NoAI:1b,Silent:1b,PersistenceRequired:1b,attributes:[{id:"minecraft:max_health",base:200d}],Health:200f}"#,
    "summon pig 3 -60 2 {NoAI:1b,Silent:1b}",
    "summon pig 4 -60 -1 {NoAI:1b,Silent:1b}",
];
const CLEANUP: &[&str] = &["kill @e[type=!player]"];
const MACES: &[(&str, f64)] = &[
    (
        "item replace entity @s weapon.mainhand with minecraft:mace",
        1.0,
    ),
    (
        "item replace entity @s weapon.mainhand with minecraft:mace",
        4.0,
    ),
    (
        "item replace entity @s weapon.mainhand with minecraft:mace",
        7.0,
    ),
    (
        r#"item replace entity @s weapon.mainhand with minecraft:mace[enchantments={"minecraft:density":5}]"#,
        4.0,
    ),
    (
        r#"item replace entity @s weapon.mainhand with minecraft:mace[enchantments={"minecraft:breach":4}]"#,
        4.0,
    ),
    (
        r#"item replace entity @s weapon.mainhand with minecraft:mace[enchantments={"minecraft:wind_burst":3}]"#,
        4.0,
    ),
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), "smashing", smash)
}

fn moved([x, z]: [f64; 2], y: f64, on_ground: bool) -> Vec<Vec<u8>> {
    let movement = MovePlayer {
        position: Some([x, y, z]),
        rotation: None,
        on_ground,
        horizontal_collision: false,
    };
    vec![play::move_player(&movement), play::client_tick_end()]
}

fn smash(party: &mut Party<'_>) {
    alone(party);
    commands(party, SETUP, SETTLE);
    for (mace, height) in MACES {
        let victims = commands(party, TARGETS, SETTLE);
        commands(
            party,
            &[&format!(
                "summon wolf 1 -60 2 {{NoAI:1b,Silent:1b,UUID:[I;7,7,7,2],Owner:{}}}",
                uuid_array(OPERATOR)
            )],
            SETTLE,
        );
        commands(party, &[mace], RECHARGE);
        let mut packets = moved(START, GROUND + height + 0.5, false);
        packets.extend(moved(START, GROUND + 0.5, false));
        packets.extend([play::attack(victims[0]), punch()]);
        party.step_for(
            OPERATOR,
            &format!("smashes from {height}"),
            &packets,
            RECHARGE,
        );
        let mut landing = moved(START, GROUND, true);
        landing.push(play::client_tick_end());
        party.step_for(OPERATOR, "lands", &landing, RECHARGE);
        commands(party, CLEANUP, DYING);
    }
}
