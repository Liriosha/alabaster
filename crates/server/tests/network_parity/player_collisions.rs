use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play::{self, MovePlayer};

use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

pub const GROUP: &str = "player-collisions";
const SETTLE: Duration = Duration::from_millis(1500);
const SCENE: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule natural_health_regeneration false",
    "gamemode survival",
    "fill 0 -61 0 20 -61 20 stone",
    "setblock 4 -60 10 scaffolding[distance=0,bottom=false]",
    "setblock 10 -61 10 powder_snow",
    "setblock 9 -61 10 air",
    "setblock 15 -61 10 powder_snow",
    "setblock 14 -61 10 farmland",
];
const ROW: f64 = 10.5;
const SCAFFOLD: f64 = 4.5;
const GROUND: f64 = -60.0;
const BESIDE_SNOW: f64 = 9.9;
const FALLING_SNOW_TOP: f64 = -60.1;
const BESIDE_BOOT_SNOW: f64 = 14.9;

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios((vanilla, None), (ours, None), GROUP, &[(OPERATOR, collide)])
}

fn collide(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    for command in SCENE {
        run(session, command);
    }
    run(session, "tp @s 2.5 -60 10.5 -90 0");
    session.step(
        "walks into the scaffolding",
        &moving([SCAFFOLD, GROUND, ROW], true),
        SETTLE,
    );
    session.step(
        "climbs onto the scaffolding",
        &moving([SCAFFOLD, GROUND + 1.0, ROW], true),
        SETTLE,
    );
    session.step(
        "sneaks",
        &[play::player_input(true), play::client_tick_end()],
        SETTLE,
    );
    session.step(
        "sneaks down through the scaffolding",
        &moving([SCAFFOLD, GROUND, ROW], true),
        SETTLE,
    );
    session.step(
        "stands up",
        &[play::player_input(false), play::client_tick_end()],
        SETTLE,
    );
    session.step(
        "walks out of the scaffolding",
        &moving([2.5, GROUND, ROW], true),
        SETTLE,
    );
    run(session, "tp @s 9.9 -55 10.5");
    let mut fall = moving([BESIDE_SNOW, -58.0, ROW], false).to_vec();
    fall.extend(moving([BESIDE_SNOW, FALLING_SNOW_TOP, ROW], true));
    fall.extend(moving([BESIDE_SNOW, GROUND, ROW], true));
    fall.extend(moving([7.5, GROUND, ROW], true));
    fall.push(play::client_tick_end());
    session.step(
        "falls onto the edge of powder snow and walks off",
        &fall,
        SETTLE,
    );
    run(
        session,
        "item replace entity @s armor.feet with leather_boots",
    );
    run(session, "tp @s 14.9 -58 10.5");
    session.step(
        "drops onto powder snow in leather boots",
        &moving([BESIDE_BOOT_SNOW, GROUND, ROW], true),
        SETTLE,
    );
    session.step(
        "walks off in leather boots",
        &moving([BESIDE_BOOT_SNOW, GROUND, 12.5], true),
        SETTLE,
    );
    run(session, "item replace entity @s armor.feet with air");
    run(session, "data get entity @s Health");
}

fn moving(position: [f64; 3], on_ground: bool) -> [Vec<u8>; 2] {
    let movement = MovePlayer {
        position: Some(position),
        rotation: None,
        on_ground,
        horizontal_collision: false,
    };
    [play::move_player(&movement), play::client_tick_end()]
}

fn run(session: &mut Session, command: &str) {
    session.step(
        &format!("/{command}"),
        &[play::chat_command(command)],
        SETTLE,
    );
}
