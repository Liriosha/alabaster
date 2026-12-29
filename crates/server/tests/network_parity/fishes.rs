use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play::{self, UseItemRequest};

use super::commands::{self, step_ticks_in_phase, synced_command};
use super::interaction::Sequence;
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scattered_scenarios;
use super::spawned::type_id;

const SETTLE: Duration = Duration::from_millis(1500);
const POND: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule mob_drops false",
    "gamemode survival",
    "tp @s 20.5 -60 0.5 -90 45",
    "tick freeze",
    "fill 22 -61 -2 24 -61 2 minecraft:water",
    "summon salmon 23.5 -61 0.5 {NoAI:1b,Silent:1b,PersistenceRequired:1b,CustomName:\"Sam\",Health:2.5f,type:\"large\",Rotation:[0f,0f]}",
    "item replace entity @s weapon.mainhand with minecraft:water_bucket",
];
const SALMON: &str = "minecraft:salmon";
const TROPICAL: &str = "minecraft:tropical_fish";
const PUFFER: &str = "minecraft:pufferfish";
const BUCKET_CHECK: &str = "data get entity @s SelectedItem";
const TROPICAL_SUMMON: &[&str] = &[
    "summon tropical_fish 23.5 -61 -1.5 {NoAI:1b,Glowing:1b,CustomName:\"Nemo\",Variant:185008385,Rotation:[0f,0f]}",
    "item replace entity @s weapon.mainhand with minecraft:water_bucket",
];
const RELEASED: &[&str] = &[
    r#"tellraw @s {"nbt":"Variant","entity":"@e[type=tropical_fish]"}"#,
    r#"tellraw @s {"nbt":"FromBucket","entity":"@e[type=tropical_fish]"}"#,
    r#"tellraw @s {"nbt":"Glowing","entity":"@e[type=tropical_fish]"}"#,
    r#"tellraw @s {"nbt":"CustomName","entity":"@e[type=tropical_fish]"}"#,
    r#"tellraw @s {"nbt":"Pos","entity":"@e[type=tropical_fish]"}"#,
    "kill @e[type=tropical_fish]",
];
const PUFFER_SUMMON: &[&str] = &[
    "summon pufferfish 23.5 -61 1.5 {NoAI:1b,PuffState:5,Rotation:[0f,0f],UUID:[I;1,2,3,61]}",
    "data get entity 00000001-0000-0002-0000-00030000003d PuffState",
    "item replace entity @s weapon.mainhand with minecraft:water_bucket",
];
const ODD_VARIANTS: &[&str] = &[
    "summon tropical_fish 23.5 -61 -0.5 {NoAI:1b,Variant:-1,UUID:[I;1,2,3,62]}",
    "data get entity 00000001-0000-0002-0000-00030000003e Variant",
    "summon salmon 23.5 -61 -0.5 {NoAI:1b,type:\"huge\",UUID:[I;1,2,3,63]}",
    "data get entity 00000001-0000-0002-0000-00030000003f type",
    "kill @e[type=!player]",
];
const RELEASE_YAW: f32 = -90.0;
const RELEASE_PITCH: f32 = 45.0;
const TRENCH: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule mob_drops false",
    "gamemode creative",
    "tp @s 20.5 -60 0.5 -90 0",
    "tick freeze",
    "setblock 30 -61 0 minecraft:water",
    "setblock 31 -61 0 minecraft:smooth_stone_slab",
];
const VICTIM: &str = "summon pig 31.5 -60.5 0.5 {NoAI:1b,Rotation:[0f,0f]}";
const PUFFING: &str =
    "summon pufferfish 30.5 -61 0.5 {PersistenceRequired:1b,Rotation:[0f,0f],UUID:[I;1,2,3,60]}";
const PUFF_TICKS: u64 = 240;
const PUFF_CHECKS: &[&str] = &[
    "data get entity 00000001-0000-0002-0000-00030000003c PuffState",
    "data get entity 00000001-0000-0002-0000-00030000003c Pos",
];
const CLEAR: &[&str] = &["kill @e[type=!player]"];
const DYING_TICKS: u64 = 25;
const RESAVE: &[&str] = &[
    "setblock 24 -64 -8 minecraft:obsidian",
    "setblock 24 -64 -8 minecraft:bedrock",
    "setblock 24 -64 8 minecraft:obsidian",
    "setblock 24 -64 8 minecraft:bedrock",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scattered_scenarios(
        (vanilla, None),
        (ours, None),
        "fishes",
        &[(OPERATOR, puffing), (OPERATOR, bucketing)],
    )
}

fn newest(session: &Session, name: &str) -> i32 {
    let kind = type_id(name);
    session
        .transcript
        .spawned
        .iter()
        .rev()
        .find(|(_, spawned)| *spawned == kind)
        .map(|(id, _)| *id)
        .expect("the fish was summoned")
}

fn scoop(target: i32) -> Vec<u8> {
    play::interact(&play::InteractRequest {
        entity: target,
        hand: 0,
        location: [0.0, 0.1, 0.0],
        secondary: false,
    })
}

fn bucketing(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    commands::run(session, POND);
    session.step(
        "scoops the salmon",
        &[scoop(newest(session, SALMON))],
        SETTLE,
    );
    commands::run(session, &[BUCKET_CHECK]);
    commands::run(session, TROPICAL_SUMMON);
    session.step(
        "scoops the tropical fish",
        &[scoop(newest(session, TROPICAL))],
        SETTLE,
    );
    commands::run(session, &[BUCKET_CHECK]);
    let hand = Sequence::default();
    let release = play::use_item(&UseItemRequest {
        hand: 0,
        sequence: hand.next(),
        yaw: RELEASE_YAW,
        pitch: RELEASE_PITCH,
    });
    session.step("releases the tropical fish", &[release], SETTLE);
    commands::run(session, &[BUCKET_CHECK]);
    commands::run(session, RELEASED);
    commands::run(session, PUFFER_SUMMON);
    session.step(
        "scoops the pufferfish",
        &[scoop(newest(session, PUFFER))],
        SETTLE,
    );
    commands::run(session, &[BUCKET_CHECK]);
    commands::run(session, ODD_VARIANTS);
    commands::run(session, RESAVE);
}

fn puffing(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    commands::run(session, TRENCH);
    let summoned = synced_command(session, VICTIM, SETTLE);
    commands::command_in_phase(session, summoned, PUFFING, SETTLE);
    step_ticks_in_phase(session, summoned, PUFF_TICKS);
    commands::run(session, PUFF_CHECKS);
    commands::run(session, CLEAR);
    step_ticks_in_phase(session, summoned, DYING_TICKS);
    commands::run(session, RESAVE);
}
