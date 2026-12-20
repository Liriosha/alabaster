use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play::{self, MovePlayer, PlayerAction};

use super::combat::command;
use super::party::{Party, compare_parties};
use super::players::OPERATOR;
use super::sight::short_view;

pub const SWIMMER: &str = "Swimmer";
const ANY_ENTITY: i32 = 0;
const SETTLE: Duration = Duration::from_millis(1500);
const OPERATOR_STOP: [f64; 3] = [-6.5, -60.0, 0.5];
const POOL: &str = "fill 4 -63 3 6 -61 5 minecraft:water";
const BREATHING: &str = "effect give Swimmer minecraft:water_breathing infinite 0 true";
const BOATS: [&str; 11] = [
    "acacia_boat",
    "bamboo_raft",
    "birch_boat",
    "cherry_boat",
    "dark_oak_boat",
    "jungle_boat",
    "mangrove_boat",
    "oak_boat",
    "pale_oak_boat",
    "poplar_boat",
    "spruce_boat",
];
const EDGE: [f64; 3] = [2.5, -60.0, 4.5];
const BOTTOM: [f64; 3] = [5.5, -63.0, 4.5];
const DIVE: &[[f64; 3]] = &[
    [2.5, -57.5, 4.5],
    [5.5, -57.5, 4.5],
    [5.5, -61.5, 4.5],
    BOTTOM,
];
const SURFACE: &[[f64; 3]] = &[[5.5, -60.5, 4.5]];
const CLIMB_OUT: &[[f64; 3]] = &[[5.5, -59.9, 4.5], [2.5, -59.9, 4.5], EDGE];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), "swimming", swim)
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

fn path(points: &[[f64; 3]]) -> Vec<Vec<u8>> {
    points
        .iter()
        .flat_map(|&position| moving(position, false))
        .collect()
}

fn settle(party: &mut Party<'_>, label: &str, points: &[[f64; 3]]) {
    party.step_for(SWIMMER, label, &path(points), SETTLE);
    let last = *points.last().expect("a path has points");
    party.step(SWIMMER, "settles", &moving(last, true));
}

fn sprint(party: &mut Party<'_>, label: &str, action: PlayerAction) {
    party.step(SWIMMER, label, &[play::player_command(ANY_ENTITY, action)]);
}

fn swim(party: &mut Party<'_>) {
    party.join(OPERATOR);
    party.step(OPERATOR, "shortens view", &[short_view()]);
    party.step(OPERATOR, "walks off", &moving(OPERATOR_STOP, true));
    command(party, OPERATOR, &["gamerule random_tick_speed 0", POOL]);
    party.join(SWIMMER);
    party.step(SWIMMER, "shortens view", &[short_view()]);
    command(party, OPERATOR, &[BREATHING]);
    for boat in BOATS {
        command(
            party,
            OPERATOR,
            &[&format!(
                "advancement grant Swimmer only minecraft:recipes/transportation/{boat}"
            )],
        );
    }
    settle(party, "dives into the pool", DIVE);
    sprint(
        party,
        "starts sprinting under water",
        PlayerAction::StartSprinting,
    );
    party.step_for(SWIMMER, "swims to the surface", &path(SURFACE), SETTLE);
    settle(party, "sinks back to the bottom", &[BOTTOM]);
    settle(party, "climbs out", CLIMB_OUT);
    sprint(party, "stops sprinting", PlayerAction::StopSprinting);
    party.leave(SWIMMER);
}
