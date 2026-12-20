use std::net::SocketAddr;
use std::time::Duration;

use super::commands::{self, step_ticks_in_phase, synced_command};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scattered_scenarios;
use super::spawned::type_id;

const SETTLE: Duration = Duration::from_millis(1500);
const GUARDIAN: &str = "minecraft:guardian";
const ELDER: &str = "minecraft:elder_guardian";
const SQUID: &str = "minecraft:squid";
const POOL: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule mob_drops false",
    "gamemode survival",
    "tp @s 20.5 -60 0.5 -90 0",
    "tick freeze",
    "fill 22 -63 -4 31 -61 4 minecraft:water",
];
const THORNED: &str = "summon guardian 24.5 -63 2.5 {NoAI:1b,Rotation:[0f,0f],Tags:[\"wet\"]}";
const BYSTANDERS: &[&str] = &[
    "summon elder_guardian 28.5 -63 -1.5 {NoAI:1b,Rotation:[0f,0f],Tags:[\"elder\"]}",
    "summon guardian 20.5 -58 4.5 {NoAI:1b,NoGravity:1b,Rotation:[0f,0f],Tags:[\"dry\"]}",
    "summon pig 18.5 -60 -2.5 {NoAI:1b,Rotation:[0f,0f],Tags:[\"first\"]}",
    "summon pig 18.5 -60 0.5 {NoAI:1b,Rotation:[0f,0f],Tags:[\"second\"]}",
    "summon pig 18.5 -60 3.5 {NoAI:1b,Rotation:[0f,0f],Tags:[\"third\"]}",
];
const SETTLE_TICKS: u64 = 1;
const HITS: &[&str] = &[
    "damage @e[tag=elder,limit=1] 1 minecraft:mob_attack by @e[tag=first,limit=1]",
    "damage @e[tag=dry,limit=1] 1 minecraft:magic by @e[tag=second,limit=1]",
    "damage @e[tag=wet,limit=1] 3 minecraft:arrow by @e[tag=third,limit=1]",
    "damage @e[tag=dry,limit=1] 2 minecraft:explosion by @e[tag=third,limit=1]",
];
const OPERATOR_HIT: &[&str] = &[
    "damage @e[tag=wet,limit=1] 1 minecraft:generic by @s",
    "data get entity @s Health",
];
const KILLS: &[&str] = &["kill @e[tag=dry,limit=1]", "kill @e[tag=elder,limit=1]"];
const DYING_TICKS: u64 = 25;
const CLEAR: &[&str] = &["kill @e[type=!player]"];
const RESAVE: &[&str] = &[
    "setblock 24 -64 -8 minecraft:obsidian",
    "setblock 24 -64 -8 minecraft:bedrock",
    "setblock 24 -64 8 minecraft:obsidian",
    "setblock 24 -64 8 minecraft:bedrock",
    "setblock 40 -64 -8 minecraft:obsidian",
    "setblock 40 -64 -8 minecraft:bedrock",
    "setblock 40 -64 8 minecraft:obsidian",
    "setblock 40 -64 8 minecraft:bedrock",
];
const VAULT: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule mob_drops false",
    "gamemode creative",
    "tp @s 20.5 -60 0.5 -90 0",
    "tick freeze",
    "fill 22 -63 -2 31 -58 2 minecraft:stone",
    "fill 24 -61 0 28 -61 0 minecraft:stone_slab[type=top,waterlogged=true]",
    "fill 25 -61 0 27 -61 0 minecraft:stone_slab[type=top]",
];
const PREY: &str = r#"summon squid 28.5 -61 0.5 {NoAI:1b,Health:6f,Rotation:[0f,0f],attributes:[{id:"minecraft:knockback_resistance",base:1.0d}]}"#;
const HUNTER: &str = "summon guardian 24.5 -61 0.5 {PersistenceRequired:1b,Rotation:[-90f,0f]}";
const HUNT_TICKS: u64 = 300;
const HUNT_CHECKS: &[&str] = &[
    "execute if entity @e[type=squid]",
    "execute if entity @e[type=guardian,nbt={Health:30.0f}]",
];
const SHRINE: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule mob_drops false",
    "gamemode survival",
    "tp @s 20.5 -60 0.5 -90 0",
    "tick freeze",
    "fill 40 -63 -3 45 -58 3 minecraft:stone",
    "fill 41 -62 -1 42 -61 0 minecraft:stone_slab[type=top,waterlogged=true]",
];
const ELDER_SUMMON: &str = "summon elder_guardian 42.0 -62 0.0 {Rotation:[0f,0f]}";
const CURSE_RATE: &[&str] = &["tick rate 100"];
const CURSE_TICKS: u64 = 1200;
const CURSE_CHECKS: &[&str] = &[
    "tick rate 20",
    "data get entity @s active_effects[{id:\"minecraft:mining_fatigue\"}].amplifier",
    "execute if entity @e[type=elder_guardian,nbt={home_radius:16,home_pos:[I;42,-62,0]}]",
    "effect clear @s",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scattered_scenarios(
        (vanilla, None),
        (ours, None),
        "guardians",
        &[(OPERATOR, thorns), (OPERATOR, laser), (OPERATOR, curse)],
    )
}

fn hide_guardian_moves(session: &mut Session) {
    session
        .transcript
        .hidden_mover_kinds
        .extend([type_id(GUARDIAN), type_id(ELDER)]);
}

fn thorns(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    commands::run(session, POOL);
    let summoned = synced_command(session, THORNED, SETTLE);
    commands::run(session, BYSTANDERS);
    step_ticks_in_phase(session, summoned, SETTLE_TICKS);
    commands::run(session, HITS);
    commands::run(session, KILLS);
    step_ticks_in_phase(session, summoned, DYING_TICKS);
    commands::run(session, OPERATOR_HIT);
    commands::run(session, CLEAR);
    step_ticks_in_phase(session, summoned, DYING_TICKS);
    commands::run(session, RESAVE);
}

fn laser(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    session.transcript.pulsing_kinds.push(type_id(SQUID));
    hide_guardian_moves(session);
    commands::run(session, VAULT);
    let summoned = synced_command(session, PREY, SETTLE);
    step_ticks_in_phase(session, summoned, SETTLE_TICKS);
    commands::command_in_phase(session, summoned, HUNTER, SETTLE);
    step_ticks_in_phase(session, summoned, HUNT_TICKS);
    commands::run(session, HUNT_CHECKS);
    commands::run(session, CLEAR);
    step_ticks_in_phase(session, summoned, DYING_TICKS);
    commands::run(session, RESAVE);
}

fn curse(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    hide_guardian_moves(session);
    commands::run(session, SHRINE);
    let summoned = synced_command(session, ELDER_SUMMON, SETTLE);
    commands::run(session, CURSE_RATE);
    step_ticks_in_phase(session, summoned, CURSE_TICKS);
    commands::run(session, CURSE_CHECKS);
    commands::run(session, CLEAR);
    step_ticks_in_phase(session, summoned, DYING_TICKS);
    commands::run(session, RESAVE);
}
