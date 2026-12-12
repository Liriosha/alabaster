use std::net::SocketAddr;
use std::time::Duration;

use calcite_data::entity_data_ids::PIG_DATA_BOOST_TIME;
use calcite_data::registry;
use calcite_protocol::play::{self, MovePlayer, MoveVehicle, UseItemRequest};

use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scattered_scenarios;

const SETTLE: Duration = Duration::from_millis(1500);
const DYING: Duration = Duration::from_millis(3500);
const PERFORM_RESPAWN: i32 = 0;
const KEPT_LOADED: &str = "forceload add -32 -32 31 31";
const ENTITY_TYPES: &str = "minecraft:entity_type";
const PIG: &str = "minecraft:pig";
const HORSE: &str = "minecraft:horse";

const HOME: &str = "tp @s 0.5 -60 0.5 0 0";
const SADDLED: &str = r#"summon pig 2.5 -60 0.5 {NoAI:1b,Silent:1b,Rotation:[90f,0f],equipment:{saddle:{id:"minecraft:saddle"}}}"#;
const BARE: &str = "summon pig -1.5 -60 0.5 {NoAI:1b,Silent:1b}";
const AFFECTED: &[&str] = &[
    r#"summon pig 0.5 -60 2.5 {NoAI:1b,Silent:1b,Rotation:[180f,0f],Tags:["fx"],equipment:{saddle:{id:"minecraft:saddle"}}}"#,
    "effect give @e[tag=fx] minecraft:speed infinite 1 true",
];
const WALLED: &[&str] = &[
    "fill 3 -61 -4 5 -59 -2 minecraft:stone",
    "fill 4 -60 -3 4 -59 -3 minecraft:air",
    "setblock 3 -60 -3 minecraft:air",
    r#"summon pig 4.5 -60 -2.5 {NoAI:1b,Silent:1b,Rotation:[0f,0f],equipment:{saddle:{id:"minecraft:saddle"}}}"#,
];
const BOXED: &[&str] = &[
    "fill -5 -61 -5 -3 -59 -3 minecraft:stone",
    "fill -4 -60 -4 -4 -59 -4 minecraft:air",
    r#"summon pig -3.5 -60 -3.5 {NoAI:1b,Silent:1b,Rotation:[45f,0f],equipment:{saddle:{id:"minecraft:saddle"}}}"#,
];
const DOOMED: &str = r#"summon pig 0.5 -60 -1.5 {NoAI:1b,Silent:1b,Tags:["doomed"],equipment:{saddle:{id:"minecraft:saddle"}}}"#;

const STEERED: &[&str] = &[
    "give @s minecraft:carrot_on_a_stick",
    r#"summon pig 2.5 -60 3.5 {NoAI:1b,Silent:1b,Rotation:[0f,0f],equipment:{saddle:{id:"minecraft:saddle"}}}"#,
];
const STEPS: [[f64; 3]; 4] = [
    [2.7, -60.0, 3.6],
    [2.9, -60.0, 3.7],
    [3.1, -60.0, 3.8],
    [3.3, -60.0, 3.8],
];
const FAR: [f64; 3] = [23.3, -60.0, 3.8];
const TELEPORTED: &str = "tp @s 0.5 -60 4.5";
const STABLED: &[&str] = &[
    "team add calm",
    "team modify calm collisionRule never",
    "team join calm @s",
    "fill 0 -61 4 4 -61 7 minecraft:stone",
    r#"summon horse 1.5 -60 5.5 {NoAI:1b,Silent:1b,Tame:1b,Rotation:[0f,0f],equipment:{saddle:{id:"minecraft:saddle"}}}"#,
];
const TROT: [[f64; 3]; 3] = [[1.7, -60.0, 5.6], [1.9, -60.0, 5.7], [2.1, -60.0, 5.8]];
const BOLT: [f64; 3] = [22.1, -60.0, 5.8];
const UNTEAM: &str = "team remove calm";

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scattered_scenarios((vanilla, None), (ours, None), "mounts", &[(OPERATOR, ride)])
}

fn entity_type(name: &str) -> i32 {
    registry(ENTITY_TYPES)
        .and_then(|types| types.id_of(name))
        .expect("vanilla has the entity type") as i32
}

fn summon(session: &mut Session, commands: &[&str]) -> i32 {
    summon_kind(session, commands, PIG)
}

fn summon_kind(session: &mut Session, commands: &[&str], name: &str) -> i32 {
    for command in commands {
        session.step(
            &format!("/{command}"),
            &[play::chat_command(command)],
            SETTLE,
        );
    }
    let wanted = entity_type(name);
    session
        .transcript
        .spawned
        .iter()
        .rev()
        .find(|(_, kind)| *kind == wanted)
        .map(|(id, _)| *id)
        .expect("the mob was summoned")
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

fn boost(session: &mut Session, label: &str, sequence: i32) {
    session.transcript.masked_data = Some(PIG_DATA_BOOST_TIME);
    session.step(
        label,
        &[play::use_item(&UseItemRequest {
            hand: 0,
            sequence,
            yaw: 45.0,
            pitch: 20.0,
        })],
        SETTLE,
    );
    session.transcript.masked_data = None;
}

fn steer(session: &mut Session) {
    let steered = summon(session, STEERED);
    session.step(
        "mounts a pig holding a carrot on a stick",
        &[use_on(steered, false)],
        SETTLE,
    );
    session.step("turns the pig", &[look(45.0, 20.0)], SETTLE);
    for (index, step) in STEPS.iter().enumerate() {
        session.step(
            &format!("drives the pig ({index})"),
            &[drive(*step)],
            SETTLE,
        );
    }
    boost(session, "boosts the pig", 1);
    boost(session, "boosts again while boosting", 2);
    session.step("drives the pig too far", &[drive(FAR)], SETTLE);
    sneak_off(session, "sneaks off the steered pig");
    session.step("/clear", &[play::chat_command("clear")], SETTLE);
}

fn trot(session: &mut Session) {
    let horse = summon_kind(session, STABLED, HORSE);
    session.step(
        "mounts a saddled tame horse",
        &[use_on(horse, false)],
        SETTLE,
    );
    session.step("turns the horse", &[look(45.0, 20.0)], SETTLE);
    for (index, step) in TROT.iter().enumerate() {
        session.step(
            &format!("rides the horse ({index})"),
            &[drive(*step)],
            SETTLE,
        );
    }
    session.step("rides the horse too far", &[drive(BOLT)], SETTLE);
    sneak_off(session, "sneaks off the horse");
    session.step(&format!("/{UNTEAM}"), &[play::chat_command(UNTEAM)], SETTLE);
}

fn sneak_off(session: &mut Session, label: &str) {
    session.step(label, &[play::player_input(true)], SETTLE);
    session.step("stands up", &[play::player_input(false)], SETTLE);
    session.step(&format!("/{HOME}"), &[play::chat_command(HOME)], SETTLE);
}

fn ride(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    command(session, "gamerule random_tick_speed 0", SETTLE);
    session.step(&format!("/{HOME}"), &[play::chat_command(HOME)], SETTLE);
    let saddled = summon(session, &[SADDLED]);
    let bare = summon(session, &[BARE]);
    session.step("uses an unsaddled pig", &[use_on(bare, false)], SETTLE);
    session.step(
        "uses a saddled pig while sneaking",
        &[use_on(saddled, true)],
        SETTLE,
    );
    session.step("mounts the saddled pig", &[use_on(saddled, false)], SETTLE);
    session.step(
        "looks around while riding",
        &[look(30.0, 10.0), look(-60.0, -20.0)],
        SETTLE,
    );
    session.step("uses its own pig again", &[use_on(saddled, false)], SETTLE);
    session.step("sneaks off the pig", &[play::player_input(true)], SETTLE);
    session.step(
        "stands up and uses the pig again at once",
        &[play::player_input(false), use_on(saddled, false)],
        SETTLE,
    );
    session.step(&format!("/{HOME}"), &[play::chat_command(HOME)], SETTLE);
    let affected = summon(session, AFFECTED);
    session.step(
        "mounts a pig with an effect",
        &[use_on(affected, false)],
        SETTLE,
    );
    session.step(
        "switches to the first pig",
        &[use_on(saddled, false)],
        SETTLE,
    );
    sneak_off(session, "sneaks off the first pig");
    let walled = summon(session, WALLED);
    session.step(
        "mounts a pig beside a wall",
        &[use_on(walled, false)],
        SETTLE,
    );
    sneak_off(session, "sneaks off beside the wall");
    let boxed = summon(session, BOXED);
    session.step("mounts a boxed pig", &[use_on(boxed, false)], SETTLE);
    sneak_off(session, "sneaks off in the box");
    steer(session);
    trot(session);
    let doomed = summon(session, &[DOOMED]);
    session.step("mounts a doomed pig", &[use_on(doomed, false)], SETTLE);
    let kill = "kill @e[tag=doomed]";
    session.step(&format!("/{kill}"), &[play::chat_command(kill)], DYING);
    session.step(&format!("/{HOME}"), &[play::chat_command(HOME)], SETTLE);
    leave_riding(session, saddled, affected);
}

fn command(session: &mut Session, command: &str, wait: Duration) {
    session.step(&format!("/{command}"), &[play::chat_command(command)], wait);
}

fn leave_riding(session: &mut Session, saddled: i32, affected: i32) {
    session.step(
        "mounts the pig with an effect again",
        &[use_on(affected, false)],
        SETTLE,
    );
    command(session, TELEPORTED, SETTLE);
    command(session, HOME, SETTLE);
    session.step(
        "mounts the first pig again",
        &[use_on(saddled, false)],
        SETTLE,
    );
    command(session, "gamemode spectator", SETTLE);
    command(session, "gamemode creative", SETTLE);
    command(session, "gamemode survival", SETTLE);
    command(session, HOME, SETTLE);
    command(session, KEPT_LOADED, SETTLE);
    command(session, "clear", SETTLE);
    session.step(
        "mounts the first pig to die on it",
        &[use_on(saddled, false)],
        SETTLE,
    );
    command(session, "kill @s", DYING);
    session.transcript.confirm_teleports = false;
    session.transcript.masked_data = Some(PIG_DATA_BOOST_TIME);
    session.step("respawns", &[play::client_command(PERFORM_RESPAWN)], DYING);
    session.transcript.masked_data = None;
}
