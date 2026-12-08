use std::net::SocketAddr;
use std::time::Duration;

use calcite_data::Direction;
use calcite_protocol::play;

use super::commands::run;
use super::interaction::{MAIN_HAND, Sequence};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;
use super::waits::STEP;

const SETTLING: Duration = Duration::from_secs(3);
const TOP: [f32; 3] = [0.5, 1.0, 0.5];
const SIDE: [f32; 3] = [0.0, 0.5, 0.5];
const DOOR: [i32; 3] = [41, -60, 42];
const LEVER: [i32; 3] = [42, -60, 40];
const BUTTON: [i32; 3] = [40, -60, 42];
const NOTE: [i32; 3] = [38, -60, 41];
const CHEST: [i32; 3] = [39, -60, 43];
const SETUP: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule block_drops false",
    "tp @s 40 -60 40",
    "item replace entity @s weapon.mainhand with air",
    "setblock 44 -60 44 sculk_sensor",
    "setblock 41 -60 42 oak_door[half=lower,facing=north]",
    "setblock 41 -59 42 oak_door[half=upper,facing=north]",
    "setblock 42 -60 40 lever[face=floor]",
    "setblock 40 -60 42 stone_button[face=floor]",
    "setblock 38 -60 41 note_block",
    "setblock 43 -60 41 iron_trapdoor",
    "setblock 39 -60 43 chest",
];
const POWER_TRAPDOOR: &[&str] = &["setblock 43 -60 40 redstone_block"];
const POWER_NOTE: &[&str] = &["setblock 38 -60 40 redstone_block"];
const APPLE: &[&str] = &["item replace entity @s weapon.mainhand with golden_apple"];
const HELMET: &[&str] = &["item replace entity @s weapon.mainhand with iron_helmet"];
const FACING: [f32; 2] = [0.0, 30.0];
const CLEAR_EFFECTS: &[&str] = &["effect clear @s"];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "vibrations",
        &[(OPERATOR, listen)],
    )
}

fn listen(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    let operator = Sequence::default();
    run(session, SETUP);
    session.listen("the sensor settles", SETTLING);
    session.step(
        "opens a door",
        &[operator.click(MAIN_HAND, DOOR, Direction::South, SIDE)],
        STEP,
    );
    session.listen("the sensor hears the door open", SETTLING);
    session.step(
        "pulls a lever",
        &[operator.click(MAIN_HAND, LEVER, Direction::Up, TOP)],
        STEP,
    );
    session.listen("the sensor hears the lever", SETTLING);
    session.step(
        "presses a button",
        &[operator.click(MAIN_HAND, BUTTON, Direction::Up, TOP)],
        STEP,
    );
    session.listen("the sensor hears the press and the release", SETTLING);
    session.step(
        "tunes a note block",
        &[operator.click(MAIN_HAND, NOTE, Direction::West, SIDE)],
        STEP,
    );
    session.listen("the sensor hears the note", SETTLING);
    session.step(
        "hits the note block",
        &[operator.start(NOTE), operator.abort(NOTE)],
        STEP,
    );
    session.listen("the sensor hears the struck note", SETTLING);
    session.step(
        "opens a chest",
        &[operator.click(MAIN_HAND, CHEST, Direction::Up, TOP)],
        STEP,
    );
    session.listen("the sensor hears the chest open", SETTLING);
    let container = session.transcript.container;
    session.step(
        "closes the chest",
        &[play::container_close(container)],
        STEP,
    );
    session.listen("the sensor hears the chest close", SETTLING);
    run(session, POWER_TRAPDOOR);
    session.listen("a powered trapdoor opens without a source", SETTLING);
    run(session, POWER_NOTE);
    session.listen("a powered note block plays without a source", SETTLING);
    run(session, APPLE);
    session.step(
        "starts eating a golden apple",
        &[operator.use_item(MAIN_HAND, FACING)],
        STEP,
    );
    session.listen("the sensor hears the eating", SETTLING);
    run(session, HELMET);
    session.step(
        "equips a helmet",
        &[operator.use_item(MAIN_HAND, FACING)],
        STEP,
    );
    session.listen("the sensor hears the helmet", SETTLING);
    run(session, CLEAR_EFFECTS);
}
