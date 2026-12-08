use std::net::SocketAddr;
use std::time::Duration;

use super::combat::MEDIC;
use super::farm::commands;
use super::party::{Party, compare_parties};
use super::players::OPERATOR;
use super::sight::moving;

pub const GROUP: &str = "amethyst-steps";
const SETTLE: Duration = Duration::from_millis(1000);
const GROUND: f64 = -60.0;
const LANE_Z: f64 = 0.5;
const START_X: f64 = 2.5;
const STRIDE: f64 = 0.8;
const STRIDES: u32 = 5;
const SCENE: &[&str] = &[
    "gamerule random_tick_speed 0",
    "fill 2 -61 0 9 -61 0 minecraft:amethyst_block",
    "gamemode survival",
    "tp @s 2.5 -60 0.5",
    "tp @a[name=!Operator] 0.5 -60 3.5",
];
const DONE: &[&str] = &["fill 2 -61 0 9 -61 0 minecraft:grass_block"];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), GROUP, chime)
}

fn chime(party: &mut Party<'_>) {
    party.join(OPERATOR);
    party.confirm_teleports(OPERATOR);
    party.join(MEDIC);
    party.confirm_teleports(MEDIC);
    commands(party, SCENE, SETTLE);
    let strides = (1..=STRIDES).flat_map(|stride| {
        moving(
            Some([START_X + STRIDE * f64::from(stride), GROUND, LANE_Z]),
            None,
            true,
        )
    });
    let walked: Vec<Vec<u8>> = strides.collect();
    party.step_for(OPERATOR, "walks along the amethyst", &walked, SETTLE);
    commands(party, DONE, SETTLE);
    party.leave(MEDIC);
    party.leave(OPERATOR);
}
