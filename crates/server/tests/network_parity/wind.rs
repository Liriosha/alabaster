use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play::{self, MovePlayer};

use super::interaction::{MAIN_HAND, Sequence};
use super::join::Session;
use super::players::{OPERATOR, uuid_array};
use super::scenario::compare_scenarios;
use super::sight::punch;
use super::spawned::last_spawned;

const STAND: [f64; 3] = [0.5, -60.0, 0.5];
const SETTLE: Duration = Duration::from_millis(1500);
const UP: [f32; 2] = [-90.0, -90.0];
const EAST: [f32; 2] = [-90.0, 0.0];
const RISE: f64 = 3.0;
const RISES: i32 = 3;
const WIND_CHARGE: &str = "minecraft:wind_charge";
const STILL_CHARGE: &str =
    "summon wind_charge 2.5 -58.5 -1.5 {Motion:[0.0d,0.0d,0.0d],acceleration_power:0.0d}";
const TARGET_CHARGE: &str =
    "summon wind_charge 3.5 -59.0 -2.5 {Motion:[0.0d,0.0d,0.0d],acceleration_power:0.0d}";
const KILL: &str = "kill @e[type=wind_charge]";
const POWER: &str = "setblock 2 -61 -2 redstone_block";
const SCENE: &[&str] = &[
    "gamerule natural_health_regeneration false",
    "tp @s 0.5 -60 0.5 -90 0",
    "fill -6 -61 -6 12 -61 6 stone",
    "fill 8 -60 -5 8 -57 5 stone",
    "setblock 7 -59 0 stone_button[face=wall,facing=west]",
    "setblock 7 -60 3 oak_door[facing=west,half=lower]",
    "setblock 7 -59 3 oak_door[facing=west,half=upper]",
    "setblock 7 -60 -4 iron_trapdoor[facing=west,half=bottom]",
    "item replace entity @s weapon.mainhand with wind_charge 4",
    r#"setblock 2 -60 -2 dispenser[facing=up]{Items:[{Slot:0b,id:"minecraft:wind_charge",count:2}]}"#,
];
const CALM: &str = "gamerule mob_griefing false";
const BREEZE_BURSTS: &[(&str, &str)] = &[
    (
        "leaves the button alone",
        "summon breeze_wind_charge 4.5 -58.75 0.5 {Motion:[0.5d,0.0d,0.0d],acceleration_power:0.0d}",
    ),
    (
        "knocks the operator up",
        "summon breeze_wind_charge 0.5 -58 1.5 {Motion:[0.0d,-0.5d,0.0d],acceleration_power:0.0d}",
    ),
];
const BUTTON_UP: &str = "execute if block 7 -59 0 stone_button[powered=false]";
const BURSTS: &[(&str, &str)] = &[
    (
        "presses the button",
        "summon wind_charge 4.5 -58.75 0.5 {Motion:[0.5d,0.0d,0.0d],acceleration_power:0.0d}",
    ),
    (
        "opens the door",
        "summon wind_charge 4.5 -59.5 3.5 {Motion:[0.5d,0.0d,0.0d],acceleration_power:0.0d}",
    ),
    (
        "leaves the iron trapdoor shut",
        "summon wind_charge 4.5 -59.75 -3.5 {Motion:[0.5d,0.0d,0.0d]}",
    ),
    (
        "knocks the operator up",
        "summon wind_charge 0.5 -58 1.5 {Motion:[0.0d,-0.5d,0.0d],acceleration_power:0.0d}",
    ),
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios((vanilla, None), (ours, None), "wind", &[(OPERATOR, burst)])
}

fn moving(y: f64, on_ground: bool) -> [Vec<u8>; 2] {
    let [x, _, z] = STAND;
    let movement = MovePlayer {
        position: Some([x, y, z]),
        rotation: None,
        on_ground,
        horizontal_collision: false,
    };
    [play::move_player(&movement), play::client_tick_end()]
}

fn fall(session: &mut Session, label: &str) {
    let mut packets = Vec::new();
    for rise in 1..=RISES {
        packets.extend(moving(STAND[1] + RISE * f64::from(rise), false));
    }
    for drop in (0..RISES).rev() {
        packets.extend(moving(STAND[1] + RISE * f64::from(drop), drop == 0));
    }
    session.step(label, &packets, SETTLE);
}

fn burst(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    for command in SCENE {
        session.step(
            &format!("/{command}"),
            &[play::chat_command(command)],
            SETTLE,
        );
    }
    session.step("stands still", &moving(STAND[1], true), SETTLE);
    let hand = Sequence::default();
    session.step(
        "throws a wind charge up and tries again during the cooldown",
        &[hand.use_item(MAIN_HAND, UP), hand.use_item(MAIN_HAND, UP)],
        SETTLE,
    );
    session.step("kills the wind charge", &[play::chat_command(KILL)], SETTLE);
    session.step(
        "powers a dispenser that shoots a wind charge up",
        &[play::chat_command(POWER)],
        SETTLE,
    );
    session.step(
        "kills the dispensed wind charge",
        &[play::chat_command(KILL)],
        SETTLE,
    );
    for (label, command) in BURSTS {
        session.step(
            &format!("a wind charge {label}"),
            &[play::chat_command(command)],
            SETTLE,
        );
    }
    fall(session, "falls back to where the burst hit it");
    fall(session, "falls again without the burst");
    deflect(session);
    breeze(session);
}

fn breeze(session: &mut Session) {
    session.step(&format!("/{CALM}"), &[play::chat_command(CALM)], SETTLE);
    for (label, command) in BREEZE_BURSTS {
        session.step(
            &format!("a breeze wind charge {label}"),
            &[play::chat_command(command)],
            SETTLE,
        );
    }
    session.step(
        &format!("/{BUTTON_UP}"),
        &[play::chat_command(BUTTON_UP)],
        SETTLE,
    );
    fall(session, "falls without grace after a breeze burst");
}

fn deflect(session: &mut Session) {
    session.step("/tick freeze", &[play::chat_command("tick freeze")], SETTLE);
    session.step(
        "summons a still wind charge",
        &[play::chat_command(STILL_CHARGE)],
        SETTLE,
    );
    let charge = last_spawned(session, WIND_CHARGE);
    session.step(
        "punches it before it can be deflected",
        &[play::attack(charge), punch()],
        SETTLE,
    );
    session.step(
        "/tick unfreeze",
        &[play::chat_command("tick unfreeze")],
        SETTLE,
    );
    let east = MovePlayer {
        position: None,
        rotation: Some(EAST),
        on_ground: true,
        horizontal_collision: false,
    };
    session.step(
        "looks east",
        &[play::move_player(&east), play::client_tick_end()],
        SETTLE,
    );
    session.step(
        "punches it where the operator looks",
        &[play::attack(charge), punch()],
        SETTLE,
    );
    session.step(
        "summons a wind charge to redirect",
        &[play::chat_command(TARGET_CHARGE)],
        SETTLE,
    );
    let snowball = format!(
        "summon snowball 3.5 -57.0 -2.5 {{Motion:[0.0d,-0.5d,0.0d],Owner:{}}}",
        uuid_array(OPERATOR)
    );
    session.step(
        "drops the operator's snowball on it",
        &[play::chat_command(&snowball)],
        SETTLE,
    );
}
