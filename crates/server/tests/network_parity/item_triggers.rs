use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play;

use super::commands;
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

pub const GROUP: &str = "item-triggers";
const SETTLE: Duration = Duration::from_millis(1500);

const SCENE: &[&str] = &[
    "gamerule mob_drops false",
    "tp @s 0.5 -60 0.5 0 0",
    "gamemode survival",
    "tick freeze",
    "clear @s",
    "summon minecraft:zombie 0.5 -60 4.5 {NoAI:1b,Silent:1b,Tags:[\"biter\"]}",
    "summon minecraft:pig 2.5 -60 2.5 {NoAI:1b,Silent:1b,Tags:[\"victim\"]}",
];
const ADVANCEMENTS: [&str; 9] = [
    "full_slot",
    "two_kinds",
    "named_change",
    "zombie_bite",
    "skeleton_bite",
    "pig_hit",
    "cow_hit",
    "saved",
    "unnamed_totem",
];
const STEPS: [(&str, &str); 6] = [
    ("gets a full stack of dirt", "give @s minecraft:dirt 64"),
    ("gets two stones", "give @s minecraft:stone 2"),
    (
        "gets a named stone",
        "give @s minecraft:stone[custom_name=\"Gem\"] 1",
    ),
    (
        "is bitten by the zombie",
        "damage @s 2 minecraft:mob_attack by @e[tag=biter,limit=1]",
    ),
    (
        "hurts the pig",
        "damage @e[tag=victim,limit=1] 1 minecraft:player_attack by @s",
    ),
    (
        "is saved by a named totem",
        "damage @s 100 minecraft:generic",
    ),
];
const BITE: usize = 3;
const TOTEM: &[&str] = &[
    "item replace entity @s weapon.offhand with minecraft:totem_of_undying[custom_name=\"Saver\"]",
];
const CLEARED: &[&str] = &[
    "clear @s",
    "effect clear @s",
    "kill @e[tag=biter]",
    "kill @e[tag=victim]",
    "tick unfreeze",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios((vanilla, None), (ours, None), GROUP, &[(OPERATOR, held)])
}

fn held(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    commands::run(session, SCENE);
    for (index, (label, command)) in STEPS.into_iter().enumerate() {
        if index == STEPS.len() - 1 {
            commands::run(session, TOTEM);
        }
        session.step(label, &[play::chat_command(command)], SETTLE);
        if index == BITE {
            super::combat::forgotten(session);
        }
        commands::check_granted(session, "held", &ADVANCEMENTS);
    }
    commands::run(session, CLEARED);
    session.step("lets the bodies vanish", &[], SETTLE);
}
