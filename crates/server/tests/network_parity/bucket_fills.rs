use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play::{self, UseItemRequest};

use super::commands;
use super::interaction::Sequence;
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scattered_scenarios;
use super::spawned::type_id;

pub const GROUP: &str = "bucket-fills";
const SETTLE: Duration = Duration::from_millis(1500);
const COD: &str = "minecraft:cod";
const YAW: f32 = -90.0;
const PITCH: f32 = 45.0;

const POND: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule mob_drops false",
    "tp @s 20.5 -60 0.5 -90 45",
    "tick freeze",
];
const WATER: &str = "fill 22 -61 -2 24 -61 2 minecraft:water";
const FISH: &str =
    "summon cod 23.5 -61 0.5 {NoAI:1b,Silent:1b,PersistenceRequired:1b,Rotation:[0f,0f]}";
const TWO_BUCKETS: &[&str] = &[
    WATER,
    "item replace entity @s weapon.mainhand with minecraft:bucket 2",
];
const ONE_BUCKET: &[&str] = &[
    "clear @s",
    WATER,
    "item replace entity @s weapon.mainhand with minecraft:bucket",
];
const CREATIVE_BUCKET: &[&str] = &[
    "clear @s",
    "gamemode creative",
    WATER,
    "item replace entity @s weapon.mainhand with minecraft:bucket",
];
const REFILLED: &[&str] = &[WATER];
const CREATIVE_SCOOP: &[&str] = &[
    "clear @s",
    WATER,
    FISH,
    "item replace entity @s weapon.mainhand with minecraft:water_bucket",
];
const SURVIVAL_SCOOP: &[&str] = &[
    "clear @s",
    "gamemode survival",
    FISH,
    "item replace entity @s weapon.mainhand with minecraft:water_bucket",
];
const GRANTED: &[&str] = &[
    "execute if entity @s[advancements={fills:any=true}]",
    "execute if entity @s[advancements={fills:water=true}]",
    "execute if entity @s[advancements={fills:fish=true}]",
    "advancement revoke @s only fills:any",
    "advancement revoke @s only fills:water",
    "advancement revoke @s only fills:fish",
];
const CLEARED: &[&str] = &[
    "clear @s",
    "fill 22 -61 -2 24 -61 2 minecraft:grass_block",
    "tick unfreeze",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scattered_scenarios((vanilla, None), (ours, None), GROUP, &[(OPERATOR, fills)])
}

fn fill(session: &mut Session, hand: &Sequence, label: &str) {
    let used = play::use_item(&UseItemRequest {
        hand: 0,
        sequence: hand.next(),
        yaw: YAW,
        pitch: PITCH,
    });
    session.step(label, &[used], SETTLE);
    commands::run(session, GRANTED);
}

fn scoop(session: &mut Session, label: &str) {
    let kind = type_id(COD);
    let fish = session
        .transcript
        .spawned
        .iter()
        .rev()
        .find(|(_, spawned)| *spawned == kind)
        .map(|(id, _)| *id)
        .expect("the cod was summoned");
    let touched = play::interact(&play::InteractRequest {
        entity: fish,
        hand: 0,
        location: [0.0, 0.1, 0.0],
        secondary: false,
    });
    session.step(label, &[touched], SETTLE);
    commands::run(session, GRANTED);
}

fn fills(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    commands::run(session, POND);
    let hand = Sequence::default();
    commands::run(session, TWO_BUCKETS);
    fill(session, &hand, "fills one of two buckets");
    commands::run(session, ONE_BUCKET);
    fill(session, &hand, "fills its only bucket");
    commands::run(session, CREATIVE_BUCKET);
    fill(session, &hand, "fills a bucket in creative");
    commands::run(session, REFILLED);
    fill(
        session,
        &hand,
        "fills a bucket in creative with a water bucket already held",
    );
    commands::run(session, CREATIVE_SCOOP);
    scoop(session, "scoops a cod in creative");
    commands::run(session, SURVIVAL_SCOOP);
    scoop(session, "scoops a cod in survival");
    commands::run(session, CLEARED);
    commands::resave_chunks(session, &["22 -60 0", "22 -60 -2"]);
}
