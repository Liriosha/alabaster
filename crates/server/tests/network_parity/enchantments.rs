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
    "gamemode survival",
    "difficulty easy",
    "gamerule advance_time false",
    "time set midnight",
    "gamerule mob_drops false",
    "gamerule natural_health_regeneration false",
];
const CLEANUP: &[&str] = &["kill @e[type=!player]"];
const HITS: &[(&str, &[&str])] = &[
    (
        r#"item replace entity @s weapon.mainhand with minecraft:stick[enchantments={"minecraft:knockback":2}]"#,
        &["summon pig ~2 ~ ~ {NoAI:1b,Silent:1b}"],
    ),
    (
        r#"item replace entity @s weapon.mainhand with minecraft:stick[enchantments={"minecraft:fire_aspect":2}]"#,
        &["summon pig ~2 ~ ~ {NoAI:1b,Silent:1b}"],
    ),
    (
        r#"item replace entity @s weapon.mainhand with minecraft:wooden_sword[enchantments={"minecraft:sweeping_edge":3}]"#,
        &[
            "summon pig ~2 ~ ~ {NoAI:1b,Silent:1b}",
            "summon cow ~2 ~ ~1 {NoAI:1b,Silent:1b}",
            "summon zombie ~6 ~ ~ {NoAI:1b,Silent:1b}",
        ],
    ),
];
const ARMOR: &[&str] = &[
    r#"item replace entity @s armor.chest with minecraft:iron_chestplate[enchantments={"minecraft:protection":4},unbreakable={}]"#,
    "damage @s 4 minecraft:generic",
    r#"item replace entity @s armor.feet with minecraft:iron_boots[enchantments={"minecraft:feather_falling":4},unbreakable={}]"#,
    "damage @s 4 minecraft:fall",
    r#"item replace entity @s armor.legs with minecraft:iron_leggings[enchantments={"minecraft:fire_protection":2},unbreakable={}]"#,
    "damage @s 4 minecraft:on_fire",
    r#"item replace entity @s armor.head with minecraft:iron_helmet[enchantments={"minecraft:blast_protection":3},unbreakable={}]"#,
    "damage @s 2 minecraft:explosion",
    "damage @s 2 minecraft:out_of_world",
    r#"item replace entity @s weapon.mainhand with minecraft:iron_sword[damage=100,enchantments={"minecraft:mending":1}]"#,
    "summon experience_orb ~ ~ ~ {Value:7}",
    "summon experience_orb ~ ~ ~ {Value:200}",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), "enchantments", enchant)
}

fn enchant(party: &mut Party<'_>) {
    alone(party);
    commands(party, SETUP, SETTLE);
    for (weapon, summons) in HITS {
        let victims = commands(party, summons, SETTLE);
        commands(party, &[weapon], RECHARGE);
        party.step_for(
            OPERATOR,
            &format!("hits {}", victims[0]),
            &[play::attack(victims[0]), punch()],
            RECHARGE,
        );
        commands(party, CLEANUP, DYING);
    }
    commands(party, ARMOR, SETTLE);
}
