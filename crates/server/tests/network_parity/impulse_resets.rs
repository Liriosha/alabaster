use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play::{self, ItemAction, MovePlayer};

use super::commands;
use super::interaction::{MAIN_HAND, Sequence, single};
use super::join::Session;
use super::players::{OPERATOR, uuid_array};
use super::scenario::compare_scenarios;

pub const GROUP: &str = "impulse-resets";
const SETTLE: Duration = Duration::from_millis(1500);
const FLIGHT: Duration = Duration::from_millis(2500);
const STAND: [f64; 3] = [0.5625, -60.0, 0.5625];
const LANDED: [f64; 3] = [4.5, -60.0, 0.5];
const UNDER: [f64; 3] = [8.5, -60.0, 0.5];
const RISEN: [f64; 3] = [0.5625, -58.0, 0.5625];
const HANG: Duration = Duration::from_millis(3000);
const UP: [f32; 2] = [-90.0, -90.0];

const SCENE: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule natural_health_regeneration false",
    "tp @s 0.5625 -60 0.5625 -90 0",
    "fill -1 -60 -1 1 -60 1 barrier",
    "setblock 0 -60 0 water",
    r#"item replace entity @s weapon.mainhand with trident[enchantments={"minecraft:riptide":1}]"#,
];
const BURST: &str =
    "summon wind_charge 0.5625 -57 1.5625 {Motion:[0.0d,-0.5d,0.0d],acceleration_power:0.0d}";
const IMPULSE: &[&str] = &["data get entity @s current_explosion_impact_pos"];
const CLEARED: &[&str] = &["fill -1 -60 -1 1 -60 1 air", "clear"];
const GATEWAY_FALL: &[&str] = &[
    "gamemode survival",
    "setblock 8 -50 0 end_gateway",
    "tp @s 8.5 -40 0.5",
];
const GATEWAY_GONE: &[&str] = &["setblock 8 -50 0 air", "gamemode creative"];
const FALL_TOP: f64 = -40.0;
const FALL_STEP: f64 = 2.0;
const FALL_STEPS: u32 = 10;

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios((vanilla, None), (ours, None), GROUP, &[(OPERATOR, resets)])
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

fn burst(session: &mut Session) {
    session.step(
        "a wind charge bursts beside the operator",
        &[play::chat_command(BURST)],
        SETTLE,
    );
    commands::run(session, IMPULSE);
}

fn resets(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    commands::run(session, SCENE);
    session.step("stands still in the water", &moving(STAND, true), SETTLE);
    burst(session);
    let hand = Sequence::default();
    session.step(
        "raises the riptide trident",
        &[hand.use_item(MAIN_HAND, UP)],
        SETTLE,
    );
    let [rise, tick_end] = moving(RISEN, false);
    session.step(
        "lets go and rises spinning",
        &[single(ItemAction::ReleaseUseItem), rise, tick_end],
        SETTLE,
    );
    commands::run(session, IMPULSE);
    session.step("hangs in the air", &[], HANG);
    burst(session);
    let pearl = format!(
        "summon ender_pearl 4.5 -58 0.5 {{Owner:{},Motion:[0.0d,-1.0d,0.0d]}}",
        uuid_array(OPERATOR)
    );
    session.step(
        "a pearl of the operator lands",
        &[play::chat_command(&pearl)],
        FLIGHT,
    );
    session.step("drops to the ground", &moving(LANDED, true), SETTLE);
    commands::run(session, IMPULSE);
    commands::run(session, CLEARED);
    commands::resave_chunks(session, &["0 -60 0"]);
    gateway_fall(session);
}

fn gateway_fall(session: &mut Session) {
    commands::run(session, GATEWAY_FALL);
    let mut fall = Vec::new();
    for step in 1..=FALL_STEPS {
        let landed = step == FALL_STEPS;
        fall.extend(moving(
            [8.5, FALL_TOP - f64::from(step) * FALL_STEP, 0.5],
            landed,
        ));
    }
    session.step(
        "falls through a gateway without an exit and lands",
        &fall,
        SETTLE,
    );
    commands::run(session, GATEWAY_GONE);
    session.step("lands under the gateway", &moving(UNDER, true), SETTLE);
    commands::resave_chunks(session, &["8 -50 0"]);
}
