use std::net::SocketAddr;
use std::time::Duration;

use calcite_data::effect_ids::DOLPHINS_GRACE;
use calcite_protocol::play::{self, PlayerAction};

use super::commands::{self, step_ticks_in_phase, synced_command};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scattered_scenarios;
use super::spawned::type_id;

const ANY_ENTITY: i32 = 0;
const SETTLE: Duration = Duration::from_millis(1500);
const DOLPHIN: &str = "minecraft:dolphin";
const POOL: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamemode creative",
    "tp @s 20.5 -60 0.5 -90 0",
    "tick freeze",
    "fill 22 -61 -6 38 -55 6 minecraft:glass hollow",
    "fill 23 -60 -5 37 -56 5 minecraft:water",
    "fill 30 -60 -2 30 -56 2 minecraft:stone",
];
const SWIMMER: &str =
    "summon dolphin 34.5 -58 0.5 {Silent:1b,Rotation:[90f,0f],Tags:[\"swimmer\"],UUID:[I;1,2,3,4]}";
const CATCHER: &[&str] = &[
    "summon dolphin 24.5 -58 4.5 {NoAI:1b,Silent:1b,CanPickUpLoot:1b,Rotation:[0f,0f],Tags:[\"catcher\"],UUID:[I;1,2,3,5]}",
    "tp @s 25.5 -59 0.5 -90 0",
];
const LOOT: &str = "summon item 24.5 -58 4.5 {Item:{id:\"minecraft:cod\",count:1},PickupDelay:0,Motion:[0d,0d,0d]}";
const GRACE_CHECK: &str =
    "data get entity @s active_effects[{id:\"minecraft:dolphins_grace\"}].amplifier";
const LASTING_GRACE: &str = "effect give @s minecraft:dolphins_grace infinite";
const CATCH_CHECK: &str = "data get entity @e[tag=catcher,limit=1] equipment.mainhand.id";
const FISH: &str = "item replace entity @s weapon.mainhand with minecraft:cod 2";
const STATE_CHECKS: &[&str] = &[
    "data get entity @e[tag=swimmer,limit=1] GotFish",
    "data get entity @e[tag=swimmer,limit=1] Moistness",
    "data get entity @e[tag=catcher,limit=1] Air",
];
const RESAVE: &[&str] = &[
    "effect clear @s minecraft:dolphins_grace",
    "setblock 24 -64 -8 minecraft:obsidian",
    "setblock 24 -64 -8 minecraft:bedrock",
    "setblock 24 -64 8 minecraft:obsidian",
    "setblock 24 -64 8 minecraft:bedrock",
    "setblock 40 -64 -8 minecraft:obsidian",
    "setblock 40 -64 -8 minecraft:bedrock",
    "setblock 40 -64 8 minecraft:obsidian",
    "setblock 40 -64 8 minecraft:bedrock",
];
const FIRST_LEG: u64 = 40;
const SWIM_TICKS: u64 = 100;
const PICKUP_TICKS: u64 = 40;
const FEED_TICKS: u64 = 40;

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scattered_scenarios(
        (vanilla, None),
        (ours, None),
        "dolphins",
        &[(OPERATOR, swim)],
    )
}

fn last_dolphins(session: &Session) -> Vec<i32> {
    let kind = type_id(DOLPHIN);
    session
        .transcript
        .spawned
        .iter()
        .filter(|(_, spawned)| *spawned == kind)
        .map(|(id, _)| *id)
        .collect()
}

fn feed(target: i32) -> Vec<u8> {
    play::interact(&play::InteractRequest {
        entity: target,
        hand: 0,
        location: [0.0, 0.3, 0.0],
        secondary: false,
    })
}

fn swim(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    commands::run(session, POOL);
    let summoned = synced_command(session, SWIMMER, SETTLE);
    commands::run(session, CATCHER);
    session.step(
        "starts sprinting under water",
        &[play::player_command(
            ANY_ENTITY,
            PlayerAction::StartSprinting,
        )],
        SETTLE,
    );
    session.transcript.refreshed_effect = Some(DOLPHINS_GRACE as i32);
    step_ticks_in_phase(session, summoned, FIRST_LEG);
    commands::run(session, &[GRACE_CHECK, LASTING_GRACE]);
    step_ticks_in_phase(session, summoned, SWIM_TICKS);
    commands::run(session, &[LOOT]);
    step_ticks_in_phase(session, summoned, PICKUP_TICKS);
    commands::run(session, &[CATCH_CHECK, FISH]);
    let swimmer = last_dolphins(session)
        .first()
        .copied()
        .expect("the swimmer was summoned");
    session.step("feeds the swimmer a cod", &[feed(swimmer)], SETTLE);
    step_ticks_in_phase(session, summoned, FEED_TICKS);
    commands::run(session, STATE_CHECKS);
    session.step(
        "stops sprinting",
        &[play::player_command(
            ANY_ENTITY,
            PlayerAction::StopSprinting,
        )],
        SETTLE,
    );
    commands::run(session, RESAVE);
}
