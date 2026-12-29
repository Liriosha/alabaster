use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play;

use super::party::{Party, compare_parties};
use super::players::OPERATOR;
use super::sight::{moving, short_view};

pub const VIEW_DISTANCE: u8 = 3;
const GENERATION: Duration = Duration::from_secs(10);
const LOADING: Duration = Duration::from_secs(3);
const FORCELOAD: [&str; 10] = [
    "forceload query",
    "forceload add 0 0",
    "forceload add 0 0",
    "forceload add -40 -40 20 8",
    "forceload query",
    "forceload query 3 3",
    "forceload query 200 200",
    "forceload add -300 -300 0 0",
    "forceload remove 0 0",
    "forceload remove all",
];
const FROZEN: [&str; 6] = [
    "tick freeze",
    "tp @s 1000.5 -60 8.5",
    "execute if loaded 8 -60 8",
    "tick unfreeze",
    "execute if loaded 8 -60 8",
    "tp @s 8.5 -60 8.5",
];
const BUILD: [&str; 8] = [
    "gamerule random_tick_speed 0",
    "fill 2 -60 2 6 -58 6 stone",
    "setblock 3 -59 3 gold_block",
    "setblock 4 -58 4 oak_planks",
    "fill 2 -60 2 6 -60 6 air",
    "setblock 12 -55 12 glass",
    "setblock 12 -55 12 air",
    "fillbiome 0 -64 0 7 -49 7 desert",
];
const GROUND: f64 = -60.0;
const FAR_X: f64 = 1000.5;
const HOME: f64 = 8.5;
const STRIDE: f64 = 8.0;
const STRIDES: u32 = 4;

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), "travel", travel)
}

fn travel(party: &mut Party<'_>) {
    party.join(OPERATOR);
    party.step(OPERATOR, "shortens view", &[short_view()]);
    party.confirm_teleports(OPERATOR);
    for command in FORCELOAD {
        party.step_for(OPERATOR, command, &[play::chat_command(command)], LOADING);
    }
    for command in BUILD {
        party.step_for(OPERATOR, command, &[play::chat_command(command)], LOADING);
    }
    party.step(
        OPERATOR,
        "flies",
        &[play::chat_command("gamemode creative")],
    );
    party.step(
        OPERATOR,
        "takes off",
        &[play::player_abilities_request(true)],
    );
    let far = format!("tp @s {FAR_X} {GROUND} {HOME}");
    party.step_for(
        OPERATOR,
        "travels far away",
        &[play::chat_command(&far)],
        GENERATION,
    );
    party.record_chunk_order(OPERATOR, true);
    for stride in 1..=STRIDES {
        let x = FAR_X + STRIDE * f64::from(stride);
        party.step_for(
            OPERATOR,
            &format!("walks to {x}"),
            &moving(Some([x, GROUND, HOME]), None, false),
            GENERATION,
        );
    }
    party.record_chunk_order(OPERATOR, false);
    let home = format!("tp @s {HOME} {GROUND} {HOME}");
    party.step_for(
        OPERATOR,
        "comes home",
        &[play::chat_command(&home)],
        GENERATION,
    );
    for command in FROZEN {
        party.step_for(OPERATOR, command, &[play::chat_command(command)], LOADING);
    }
    party.leave(OPERATOR);
}
