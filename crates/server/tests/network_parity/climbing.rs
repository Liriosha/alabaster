use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play::{self, MovePlayer};

use super::combat::command;
use super::party::{Party, compare_parties};
use super::players::OPERATOR;
use super::sight::short_view;

pub const CLIMBER: &str = "Climber";
const SETTLE: Duration = Duration::from_millis(1500);
const OPERATOR_STOP: [f64; 3] = [-6.5, -60.0, 0.5];
const AWAY: &str = "tp @s -96.5 -60 0.5";
const SETUP: &[&str] = &[
    "gamerule natural_health_regeneration false",
    "gamerule random_tick_speed 0",
    "fill 10 -60 5 10 -54 5 minecraft:stone",
    "fill 10 -60 4 10 -54 4 minecraft:ladder[facing=north]",
];
const LADDER: [f64; 2] = [10.5, 4.5];
const OPEN_AIR: [f64; 2] = [12.5, 3.5];
const GROUND: f64 = -60.0;
const STAGE: f64 = 1.5;
const STAGES: u32 = 3;
const DROP: f64 = 4.5;

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), "climbing", climb)
}

fn at([x, z]: [f64; 2], y: f64, on_ground: bool) -> [Vec<u8>; 2] {
    let movement = MovePlayer {
        position: Some([x, y, z]),
        rotation: None,
        on_ground,
        horizontal_collision: false,
    };
    [play::move_player(&movement), play::client_tick_end()]
}

fn stage(height: u32) -> f64 {
    GROUND + STAGE * f64::from(height)
}

fn rise(party: &mut Party<'_>, column: [f64; 2], label: &str, stages: &[u32]) {
    for &height in stages {
        let y = stage(height);
        party.step(CLIMBER, &format!("{label} to {y}"), &at(column, y, false));
    }
}

fn settle(party: &mut Party<'_>, column: [f64; 2], label: &str, packets: &[Vec<u8>]) {
    party.step_for(CLIMBER, label, packets, SETTLE);
    party.step(CLIMBER, "settles", &at(column, GROUND, true));
}

fn descend(party: &mut Party<'_>, column: [f64; 2], label: &str, stages: &[u32]) {
    rise(party, column, label, stages);
    settle(
        party,
        column,
        &format!("{label} to the ground"),
        &at(column, GROUND, false),
    );
}

fn drop(party: &mut Party<'_>, column: [f64; 2], label: &str) {
    let mut packets = Vec::new();
    packets.extend(at(column, GROUND + DROP, false));
    packets.extend(at(column, GROUND, false));
    settle(party, column, label, &packets);
}

fn climb(party: &mut Party<'_>) {
    party.join(OPERATOR);
    party.step(OPERATOR, "shortens view", &[short_view()]);
    party.step(
        OPERATOR,
        "walks off",
        &[play::move_player(&MovePlayer {
            position: Some(OPERATOR_STOP),
            rotation: None,
            on_ground: true,
            horizontal_collision: false,
        })],
    );
    for line in SETUP {
        command(party, OPERATOR, &[line]);
    }
    party.join(CLIMBER);
    party.step(CLIMBER, "shortens view", &[short_view()]);
    party.step(
        CLIMBER,
        "sneaks",
        &[play::player_input(true), play::client_tick_end()],
    );
    party.step(CLIMBER, "steps onto the ladder", &at(LADDER, GROUND, true));
    rise(party, LADDER, "climbs", &[1, 2, STAGES]);
    rise(party, LADDER, "climbs down", &[2, 1]);
    party.step(CLIMBER, "reaches the ground", &at(LADDER, GROUND, false));
    let stand_up = [play::player_input(false), play::client_tick_end()];
    settle(party, LADDER, "stands up", &stand_up);
    party.step(CLIMBER, "steps off the ladder", &at(OPEN_AIR, GROUND, true));
    command(party, OPERATOR, &[AWAY]);
    command(
        party,
        OPERATOR,
        &["effect give Climber minecraft:slow_falling 30 0 true"],
    );
    rise(party, OPEN_AIR, "rises", &[STAGES]);
    descend(party, OPEN_AIR, "drifts down", &[2, 1]);
    command(
        party,
        OPERATOR,
        &["effect give Climber minecraft:levitation 30 0 true"],
    );
    command(
        party,
        OPERATOR,
        &["effect clear Climber minecraft:slow_falling"],
    );
    rise(party, OPEN_AIR, "levitates", &[STAGES, 2, 1]);
    command(
        party,
        OPERATOR,
        &["effect clear Climber minecraft:levitation"],
    );
    settle(party, OPEN_AIR, "lands", &at(OPEN_AIR, GROUND, false));
    command(
        party,
        OPERATOR,
        &["effect give Climber minecraft:jump_boost 30 0 true"],
    );
    drop(party, OPEN_AIR, "jumps and lands");
    command(party, OPERATOR, &["effect clear Climber"]);
    drop(party, OPEN_AIR, "jumps and lands again");
    party.step_for(CLIMBER, "waits out its hurt time", &[], SETTLE);
    party.leave(CLIMBER);
}
