use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play::{self, MovePlayer, PlayerAction};

use super::combat::command;
use super::interaction::{MAIN_HAND, Sequence};
use super::party::{Party, compare_parties};
use super::players::OPERATOR;
use super::sight::short_view;

pub const GLIDER: &str = "Glider";
const ANY_ENTITY: i32 = 0;
const SETTLE: Duration = Duration::from_millis(1500);
const ROCKET_LIFE: Duration = Duration::from_millis(2500);
const AWAY: &str = "tp @s -96.5 -60 0.5";
const SETUP: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule natural_health_regeneration false",
];
const WINGS: &str =
    "item replace entity Glider armor.chest with minecraft:elytra[minecraft:unbreakable={}]";
const WORN_WINGS: &str =
    "item replace entity Glider armor.chest with minecraft:elytra[minecraft:damage=431]";
const ROCKETS: &str = "item replace entity Glider weapon.mainhand with minecraft:firework_rocket 2";
const EAST: [f32; 2] = [-90.0, 0.0];
const START: [f64; 3] = [4.5, -60.0, 0.5];
const HEIGHT: f64 = 8.0;
const STRIDE: f64 = 3.0;
const DROP: f64 = 2.0;
const GLIDES: u32 = 4;

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), "gliding", glide)
}

fn at(position: [f64; 3], on_ground: bool) -> [Vec<u8>; 2] {
    let movement = MovePlayer {
        position: Some(position),
        rotation: None,
        on_ground,
        horizontal_collision: false,
    };
    [play::move_player(&movement), play::client_tick_end()]
}

fn spread_wings(party: &mut Party<'_>, label: &str) {
    party.step(
        GLIDER,
        label,
        &[play::player_command(
            ANY_ENTITY,
            PlayerAction::StartFallFlying,
        )],
    );
}

fn fly(party: &mut Party<'_>, label: &str, start: [f64; 3]) -> [f64; 3] {
    fly_boosted(party, label, start, false)
}

fn fly_boosted(party: &mut Party<'_>, label: &str, [x, y, z]: [f64; 3], boosted: bool) -> [f64; 3] {
    party.step(
        GLIDER,
        &format!("{label} jumps up"),
        &at([x, y + HEIGHT, z], false),
    );
    spread_wings(party, &format!("{label} spreads its wings"));
    if boosted {
        party.step_for(
            GLIDER,
            &format!("{label} fires a rocket until it pops"),
            &[Sequence::default().use_item(MAIN_HAND, EAST)],
            ROCKET_LIFE,
        );
    }
    let mut position = [x, y + HEIGHT, z];
    for glide in 1..=GLIDES {
        position = [position[0] + STRIDE, position[1] - DROP, position[2]];
        party.step(
            GLIDER,
            &format!("{label} glides {glide}"),
            &at(position, false),
        );
    }
    party.step_for(
        GLIDER,
        &format!("{label} reaches the ground"),
        &at(position, false),
        SETTLE,
    );
    party.step(GLIDER, &format!("{label} lands"), &at(position, true));
    position
}

fn glide(party: &mut Party<'_>) {
    party.join(OPERATOR);
    party.step(OPERATOR, "shortens view", &[short_view()]);
    command(party, OPERATOR, SETUP);
    command(party, OPERATOR, &[AWAY]);
    party.join(GLIDER);
    party.step(GLIDER, "shortens view", &[short_view()]);
    spread_wings(party, "spreads its wings without any");
    command(party, OPERATOR, &[WINGS]);
    spread_wings(party, "spreads its wings on the ground");
    let landed = fly(party, "with wings", START);
    command(party, OPERATOR, &[ROCKETS]);
    party.step(
        GLIDER,
        "fires a rocket on the ground",
        &[Sequence::default().use_item(MAIN_HAND, EAST)],
    );
    let landed = fly_boosted(party, "with a rocket", landed, true);
    command(party, OPERATOR, &[WORN_WINGS]);
    fly(party, "with worn wings", landed);
    party.step_for(GLIDER, "waits out its hurt time", &[], SETTLE);
    party.leave(GLIDER);
}
