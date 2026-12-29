use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play;

use super::farm::{alone, commands};
use super::party::{Party, compare_parties};
use super::players::OPERATOR;
use super::sight::punch;

const SETTLE: Duration = Duration::from_millis(1500);
const RECHARGE: Duration = Duration::from_millis(2000);
const DYING: Duration = Duration::from_millis(3500);
const SETUP: &[&str] = &[
    "difficulty easy",
    "gamerule advance_time false",
    "time set midnight",
    "gamerule mob_drops false",
];
const VICTIMS: &[&str] = &[
    "summon pig ~2 ~ ~ {NoAI:1b,Silent:1b}",
    "summon zombie ~-2 ~ ~ {NoAI:1b,Silent:1b}",
];
const CLEANUP: &[&str] = &["kill @e[type=pig]", "kill @e[type=zombie]"];
const WEAPONS: &[&str] = &[
    r#"item replace entity @s weapon.mainhand with minecraft:stick[enchantments={"minecraft:sharpness":5}]"#,
    r#"item replace entity @s weapon.mainhand with minecraft:stick[enchantments={"minecraft:smite":3}]"#,
    r#"item replace entity @s weapon.mainhand with minecraft:stick[enchantments={"minecraft:bane_of_arthropods":2}]"#,
    r#"item replace entity @s weapon.mainhand with minecraft:stick[enchantments={"minecraft:impaling":4}]"#,
    r#"item replace entity @s weapon.mainhand with minecraft:stick[enchantments={"minecraft:power":5}]"#,
    "item replace entity @s weapon.mainhand with minecraft:stick",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), "enchanted", strike)
}

fn strike(party: &mut Party<'_>) {
    alone(party);
    commands(party, SETUP, SETTLE);
    for weapon in WEAPONS {
        let victims = commands(party, VICTIMS, SETTLE);
        commands(party, &[weapon], RECHARGE);
        for victim in &victims {
            party.step_for(
                OPERATOR,
                &format!("hits {victim}"),
                &[play::attack(*victim), punch()],
                RECHARGE,
            );
        }
        commands(party, CLEANUP, DYING);
    }
}
