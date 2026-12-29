use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play::{self, MovePlayer, MoveVehicle};

use super::commands::{self, step_ticks_in_phase, synced_command};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scattered_scenarios;
use super::spawned::last_spawned;

const SETTLE: Duration = Duration::from_millis(1500);
const DYING: Duration = Duration::from_millis(3500);
const STRIDER: &str = "minecraft:strider";
const HOME: &str = "tp @s 0.5 -60 0.5 0 0";
const SETUP: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule mob_drops false",
    "team add calm",
    "team modify calm collisionRule never",
    "team join calm @s",
    HOME,
];
const UNTEAM: &str = "team remove calm";
const PLAIN: &str = r#"summon strider 2.5 -60 0.5 {NoAI:1b,Rotation:[90f,0f],Tags:["plain"]}"#;
const BABY: &str = r#"summon strider -1.5 -60 0.5 {NoAI:1b,Age:-24000,Tags:["baby"]}"#;
const LOVER: &str = r#"summon strider 0.5 -60 3.5 {NoAI:1b,InLove:200,Tags:["lover"]}"#;
const FUNGUS: &[&str] = &["item replace entity @s weapon.mainhand with minecraft:warped_fungus 3"];
const SADDLES: &[&str] = &["item replace entity @s weapon.mainhand with minecraft:saddle 2"];
const EMPTY: &[&str] = &["item replace entity @s weapon.mainhand with minecraft:air"];
const WALLED: &[&str] = &[
    "fill 3 -61 -6 5 -59 -4 minecraft:stone",
    "fill 4 -60 -5 4 -59 -5 minecraft:air",
    "setblock 3 -60 -5 minecraft:air",
    r#"summon strider 4.5 -60 -4.5 {NoAI:1b,Silent:1b,Rotation:[0f,0f],equipment:{saddle:{id:"minecraft:saddle"}}}"#,
];
const STEERED: &[&str] = &[
    "item replace entity @s weapon.mainhand with minecraft:warped_fungus_on_a_stick",
    r#"summon strider 2.5 -60 3.5 {NoAI:1b,Silent:1b,Rotation:[0f,0f],equipment:{saddle:{id:"minecraft:saddle"}}}"#,
];
const STEPS: [[f64; 3]; 3] = [[2.7, -60.0, 3.6], [2.9, -60.0, 3.7], [3.1, -60.0, 3.8]];
const HURTS: &[&str] = &[
    "damage @e[tag=lover,limit=1] 2 minecraft:generic",
    "damage @e[tag=baby,limit=1] 1 minecraft:magic",
];
const SOAKED: &[&str] = &[
    "fill -4 -60 -4 -2 -60 -2 minecraft:glass",
    "setblock -3 -60 -3 minecraft:water",
    r#"summon strider -2.5 -60 -2.5 {NoAI:1b,Health:2f,Tags:["soaked"]}"#,
];
const RECORDS: &[&str] = &[
    "execute if entity @e[tag=plain,nbt={InLove:600}]",
    "execute if entity @e[tag=baby,nbt={Age:-21600}]",
    "execute if entity @e[tag=lover,nbt={InLove:200}]",
    "execute if entity @e[tag=soaked]",
];
const CLEAR: &[&str] = &["kill @e[type=strider]"];

const WARMTH: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule mob_drops false",
    "tp @s 6.5 -60 0.5 -90 0",
    "tick freeze",
    "fill 8 -62 -1 14 -57 5 minecraft:stone",
    "fill 9 -60 0 9 -58 0 minecraft:air",
    "fill 11 -61 0 11 -61 0 minecraft:lava",
    "fill 11 -60 0 11 -58 0 minecraft:air",
    "fill 9 -60 3 9 -58 3 minecraft:air",
    "fill 11 -61 3 11 -61 3 minecraft:lava",
    "fill 11 -60 3 11 -58 3 minecraft:air",
    "fill 13 -60 0 13 -58 0 minecraft:water",
];
const COLD: &str = r#"summon strider 9.5 -60 0.5 {Silent:1b,Tags:["cold"]}"#;
const WARMED: &[&str] = &[
    r#"summon strider 11.5 -61 0.5 {Silent:1b,Tags:["warm"]}"#,
    r#"summon strider 9.5 -60 3.5 {Silent:1b,Tags:["cold_mount"],Passengers:[{id:"minecraft:strider",Silent:1b,Age:-24000,Tags:["cold_rider"]}]}"#,
    r#"summon strider 11.5 -61 3.5 {Silent:1b,Tags:["warm_mount"],Passengers:[{id:"minecraft:strider",Silent:1b,Age:-24000,Tags:["warm_rider"]}]}"#,
    r#"summon strider 13.5 -60 0.5 {Silent:1b,Health:3f,Tags:["wet"]}"#,
];
const WARMTH_TICKS: u64 = 30;
const WARMTH_RECORDS: &[&str] = &[
    "execute if entity @e[tag=warm,nbt={OnGround:1b}]",
    "execute if entity @e[tag=wet]",
    "execute if entity @e[tag=cold,nbt={FallDistance:0f}]",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scattered_scenarios(
        (vanilla, None),
        (ours, None),
        "striders",
        &[(OPERATOR, herd), (OPERATOR, warmth)],
    )
}

fn summon(session: &mut Session, commands: &[&str]) -> i32 {
    commands::run(session, commands);
    last_spawned(session, STRIDER)
}

fn use_on(target: i32, secondary: bool) -> Vec<u8> {
    play::interact(&play::InteractRequest {
        entity: target,
        hand: 0,
        location: [0.0, 0.5, 0.0],
        secondary,
    })
}

fn look(yaw: f32, pitch: f32) -> Vec<u8> {
    play::move_player(&MovePlayer {
        position: None,
        rotation: Some([yaw, pitch]),
        on_ground: false,
        horizontal_collision: false,
    })
}

fn drive(position: [f64; 3]) -> Vec<u8> {
    play::move_vehicle(&MoveVehicle {
        position,
        rotation: [45.0, 10.0],
        on_ground: true,
    })
}

fn sneak_off(session: &mut Session, label: &str) {
    session.step(label, &[play::player_input(true)], SETTLE);
    session.step("stands up", &[play::player_input(false)], SETTLE);
    commands::run(session, &[HOME]);
}

fn herd(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    commands::run(session, SETUP);
    let plain = summon(session, &[PLAIN]);
    let baby = summon(session, &[BABY]);
    let lover = summon(session, &[LOVER]);
    commands::run(session, FUNGUS);
    session.step("feeds a strider", &[use_on(plain, false)], SETTLE);
    session.step("feeds a baby strider", &[use_on(baby, false)], SETTLE);
    session.step("feeds a strider in love", &[use_on(lover, false)], SETTLE);
    commands::run(session, SADDLES);
    session.step("saddles a baby strider", &[use_on(baby, false)], SETTLE);
    session.step("saddles a strider", &[use_on(plain, false)], SETTLE);
    session.step(
        "uses a saddle on a saddled strider",
        &[use_on(plain, false)],
        SETTLE,
    );
    sneak_off(session, "sneaks off the strider");
    commands::run(session, EMPTY);
    session.step(
        "uses a saddled strider while sneaking",
        &[use_on(plain, true)],
        SETTLE,
    );
    session.step(
        "mounts the saddled strider",
        &[use_on(plain, false)],
        SETTLE,
    );
    session.step(
        "looks around while riding",
        &[look(30.0, 10.0), look(-60.0, -20.0)],
        SETTLE,
    );
    sneak_off(session, "sneaks off again");
    let walled = summon(session, WALLED);
    session.step(
        "mounts a strider beside a wall",
        &[use_on(walled, false)],
        SETTLE,
    );
    sneak_off(session, "sneaks off beside the wall");
    steer(session);
    commands::run(session, HURTS);
    commands::run(session, SOAKED);
    session.step("waits for the soaked strider", &[], DYING);
    commands::run(session, RECORDS);
    commands::run(session, CLEAR);
    session.step("waits for the herd to die", &[], DYING);
    commands::run(session, &[UNTEAM]);
}

fn steer(session: &mut Session) {
    let steered = summon(session, STEERED);
    session.step(
        "mounts a strider holding a warped fungus on a stick",
        &[use_on(steered, false)],
        SETTLE,
    );
    session.step("turns the strider", &[look(45.0, 20.0)], SETTLE);
    for (index, step) in STEPS.iter().enumerate() {
        session.step(
            &format!("drives the strider ({index})"),
            &[drive(*step)],
            SETTLE,
        );
    }
    sneak_off(session, "sneaks off the steered strider");
}

fn warmth(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    commands::run(session, WARMTH);
    let summoned = synced_command(session, COLD, SETTLE);
    commands::run(session, WARMED);
    step_ticks_in_phase(session, summoned, WARMTH_TICKS);
    commands::run(session, WARMTH_RECORDS);
    commands::run(session, CLEAR);
    step_ticks_in_phase(session, summoned, WARMTH_TICKS);
}
