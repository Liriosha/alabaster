use std::net::SocketAddr;
use std::time::Duration;

use calcite_data::Direction;
use calcite_protocol::play;

use super::commands::run;
use super::interaction::{MAIN_HAND, Sequence};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;
use super::spawned::type_id;
use super::waits::STEP;

pub const GROUP: &str = "event-sources";

const SETTLING: Duration = Duration::from_secs(3);
const SIDE: [f32; 3] = [0.0, 0.5, 0.5];
const PUMPKIN: [i32; 3] = [41, -60, 42];
const FENCE: [i32; 3] = [38, -60, 41];
const PIG: &str = "minecraft:pig";
const SETUP: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamemode creative",
    "tp @s 40.5 -60 40.5",
    "setblock 44 -60 44 sculk_sensor",
    "setblock 41 -60 42 pumpkin",
    "setblock 38 -60 41 oak_fence",
    "setblock 39 -60 38 stone",
    "setblock 43 -60 38 stone",
    "setblock 40 -60 38 tripwire_hook[facing=east]",
    "setblock 42 -60 38 tripwire_hook[facing=west]",
];
const STRING: &[&str] = &["setblock 41 -60 38 tripwire"];
const TRIP: &[&str] = &["summon armor_stand 41.5 -60 38.5 {NoGravity:1b,Tags:[\"weight\"]}"];
const LEAVE: &[&str] = &["tp @e[tag=weight] 80.5 -60 80.5"];
const SHEARS: &[&str] = &["item replace entity @s weapon.mainhand with shears"];
const LEAD: &[&str] = &["item replace entity @s weapon.mainhand with lead 8"];
const HEN: &[&str] = &["summon chicken 44.5 -60 36.5 {NoAI:1b,Silent:1b,EggLayTime:20}"];
const AWAY: &[&str] = &["tp @s 40.5 -60 47.5"];
const CLEANUP: &[&str] = &[
    "setblock 44 -60 44 air",
    "kill @e[type=item]",
    "kill @e[tag=weight]",
];
const SWINE: &[&str] = &["summon pig 38.5 -60 39.5 {NoAI:1b,Silent:1b}"];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios((vanilla, None), (ours, None), GROUP, &[(OPERATOR, listen)])
}

fn use_on(target: i32) -> Vec<u8> {
    play::interact(&play::InteractRequest {
        entity: target,
        hand: 0,
        location: [0.0, 0.5, 0.0],
        secondary: false,
    })
}

fn listen(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    session.transcript.scattered_drops = true;
    let operator = Sequence::default();
    run(session, SETUP);
    session.listen("the sensor settles", SETTLING);
    run(session, STRING);
    session.listen("the sensor hears the hooks attach", SETTLING);
    run(session, TRIP);
    session.listen("the sensor hears the hooks click on", SETTLING);
    run(session, LEAVE);
    session.listen("the sensor hears the hooks click off", SETTLING);
    run(session, SHEARS);
    session.step(
        "carves a pumpkin",
        &[operator.click(MAIN_HAND, PUMPKIN, Direction::West, SIDE)],
        STEP,
    );
    session.listen("the sensor hears the shears", SETTLING);
    run(session, HEN);
    session.listen("the sensor hears the hen lay an egg", SETTLING);
    run(session, &["kill @e[type=chicken]", "kill @e[type=item]"]);
    session.listen("the sensor hears the hen die", SETTLING);
    run(session, LEAD);
    run(session, SWINE);
    let kind = type_id(PIG);
    let pig = session
        .transcript
        .spawned
        .iter()
        .rev()
        .find(|(_, spawned)| *spawned == kind)
        .map(|(id, _)| *id)
        .expect("the pig was spawned");
    session.step("leashes the pig", &[use_on(pig)], STEP);
    session.listen("a tied lead makes no event", SETTLING);
    session.step("unties the pig", &[use_on(pig)], STEP);
    session.listen("the sensor hears the lead come off", SETTLING);
    session.step("leashes the pig again", &[use_on(pig)], STEP);
    session.step(
        "ties it to the fence",
        &[operator.click(MAIN_HAND, FENCE, Direction::East, [1.0, 0.5, 0.5])],
        STEP,
    );
    session.listen("the sensor hears the knot", SETTLING);
    run(session, AWAY);
    run(session, &["kill @e[type=pig]"]);
    session.listen("the sensor hears the pig die", SETTLING);
    run(session, CLEANUP);
    session.listen("the sensor settles again", SETTLING);
}
