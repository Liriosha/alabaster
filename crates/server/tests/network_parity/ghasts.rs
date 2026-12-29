use std::net::SocketAddr;
use std::time::Duration;

use super::commands;
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scattered_scenarios;

const SETTLE: Duration = Duration::from_millis(1500);
const DYING: Duration = Duration::from_millis(3500);

const HANGAR: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule mob_drops false",
    "tp @s 0.5 -60 0.5 0 0",
    r#"summon ghast 9.5 -58 0.5 {NoAI:1b,Tags:["hit"]}"#,
    r#"summon ghast -8.5 -58 0.5 {NoAI:1b,Tags:["reflected"],attributes:[{id:"minecraft:knockback_resistance",base:1.0d}]}"#,
    r#"summon ghast 0.5 -58 10.5 {NoAI:1b,Tags:["burned"]}"#,
    r#"summon ghast 0.5 -58 -9.5 {NoAI:1b,ExplosionPower:3b,Tags:["power"]}"#,
    r#"summon ghast 10.5 -58 10.5 {NoAI:1b,Invulnerable:1b,Tags:["shielded"]}"#,
    r#"summon fireball 0.5 -55 0.5 {acceleration_power:0d,Tags:["ball"]}"#,
];
const HURTS: &[&str] = &[
    "damage @e[tag=hit,limit=1] 3 minecraft:generic",
    "damage @e[tag=burned,limit=1] 3 minecraft:in_fire",
    "damage @e[tag=burned,limit=1] 3 minecraft:fireball by @e[tag=ball,limit=1]",
    "damage @e[tag=reflected,limit=1] 1 minecraft:fireball by @e[tag=ball,limit=1] from @s",
    "damage @e[tag=shielded,limit=1] 1 minecraft:fireball by @e[tag=ball,limit=1] from @s",
];
const AIMED: &[&str] = &[
    "tick freeze",
    r#"summon pig 20.5 -60 0.5 {NoAI:1b,Silent:1b,Tags:["struck","by_ball"],DeathLootTable:"minecraft:empty"}"#,
    r#"summon pig 20.5 -60 4.5 {NoAI:1b,Silent:1b,Tags:["struck","by_rocket"],DeathLootTable:"minecraft:empty"}"#,
    r#"summon pig 20.5 -60 8.5 {NoAI:1b,Silent:1b,Tags:["struck","by_flask"],DeathLootTable:"minecraft:empty"}"#,
    r#"summon fireball 0.5 -50 20.5 {acceleration_power:0d,Motion:[0.3d,0.0d,0.4d],Tags:["aimed","moving"]}"#,
    r#"summon firework_rocket 22.5 -60 5.5 {Tags:["aimed","rocket"]}"#,
    r#"summon splash_potion 19.5 -60 6.5 {NoGravity:1b,Tags:["aimed","flask"]}"#,
    "damage @e[tag=by_ball,limit=1] 1 minecraft:fireball by @e[tag=moving,limit=1]",
    "damage @e[tag=by_rocket,limit=1] 1 minecraft:fireworks by @e[tag=rocket,limit=1] from @s",
    "damage @e[tag=by_flask,limit=1] 1 minecraft:indirect_magic by @e[tag=flask,limit=1]",
    "data get entity @e[tag=by_ball,limit=1] Motion",
    "data get entity @e[tag=by_rocket,limit=1] Motion",
    "data get entity @e[tag=by_flask,limit=1] Motion",
    "kill @e[tag=aimed]",
    "kill @e[tag=struck]",
    "tick unfreeze",
];
const RECORDS: &[&str] = &[
    "data get entity @e[tag=hit,limit=1] Health",
    "data get entity @e[tag=burned,limit=1] Health",
    "data get entity @e[tag=shielded,limit=1] Health",
    "execute if entity @e[tag=reflected]",
    "data get entity @e[tag=power,limit=1] ExplosionPower",
    "data get entity @e[tag=hit,limit=1] ExplosionPower",
    "kill @e[type=fireball]",
    "kill @e[type=ghast]",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scattered_scenarios(
        (vanilla, None),
        (ours, None),
        "ghasts",
        &[(OPERATOR, hangar)],
    )
}

fn hangar(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    commands::run(session, HANGAR);
    session.step("lets the ghasts settle", &[], SETTLE);
    commands::run(session, HURTS);
    session.step("waits for the reflected kill", &[], DYING);
    commands::run(session, RECORDS);
    session.step("waits for the ghasts to die", &[], DYING);
    commands::run(session, AIMED);
    session.step("waits for the struck pigs to die", &[], DYING);
}
