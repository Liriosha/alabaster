use std::net::SocketAddr;

use calcite_data::Direction;

use super::combat::command;
use super::interaction::{MAIN_HAND, Sequence, select};
use super::party::{Party, compare_parties};
use super::placing::ground;
use super::players::OPERATOR;

pub const STOKER: &str = "Stoker";
pub const KINDLER: &str = "Kindler";
pub const SETUP: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule tnt_explodes false",
];

const BLOCKS: [&str; 5] = [
    "setblock 2 -60 -2 twisting_vines[age=3]",
    "setblock 3 -60 -1 pumpkin",
    "setblock 2 -60 0 tnt",
    "setblock 3 -60 1 candle_cake",
    "setblock 2 -60 2 candle",
];
const FLINT: i16 = 0;
const CHARGE: i16 = 1;
const SHEARS: i16 = 2;
const EMPTY: i16 = 3;
const TOP_OF_CANDLE: [f32; 3] = [0.5, 0.9, 0.5];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), "igniting", ignite)
}

fn ignite(party: &mut Party<'_>) {
    let stoker = Sequence::default();
    let kindler = Sequence::default();
    party.join(OPERATOR);
    command(party, OPERATOR, &["setworldspawn -100 -60 -100"]);
    for line in BLOCKS {
        command(party, OPERATOR, &[line]);
    }
    party.leave(OPERATOR);
    party.join(STOKER);
    party.join(KINDLER);
    party.scatter_drops();
    party.step(
        STOKER,
        "lights grass",
        &[select(FLINT), stoker.place_on_top(ground(1, 1))],
    );
    party.step(
        KINDLER,
        "smothers the fire",
        &[kindler.place_on_top(ground(1, 1))],
    );
    party.step(
        STOKER,
        "throws a fire charge on grass",
        &[select(CHARGE), stoker.place_on_top(ground(1, -1))],
    );
    party.step(
        KINDLER,
        "smothers that fire",
        &[kindler.place_on_top(ground(1, -1))],
    );
    party.step(
        STOKER,
        "tries the disabled TNT",
        &[select(FLINT), stoker.place_on_top([2, -60, 0])],
    );
    party.step(
        KINDLER,
        "smothers the fire on the TNT",
        &[kindler.place_on_top([2, -60, 0])],
    );
    party.step(
        STOKER,
        "finds no room for fire",
        &[stoker.place_on_top(ground(2, 0))],
    );
    party.step(
        STOKER,
        "lights a candle",
        &[stoker.place_on_top([2, -60, 2])],
    );
    party.step(
        STOKER,
        "lights a candle cake",
        &[stoker.click(MAIN_HAND, [3, -60, 1], Direction::Up, TOP_OF_CANDLE)],
    );
    party.step(
        STOKER,
        "blows out the candle",
        &[select(EMPTY), stoker.place_on_top([2, -60, 2])],
    );
    party.step(
        STOKER,
        "blows out the candle cake",
        &[stoker.click(MAIN_HAND, [3, -60, 1], Direction::Up, TOP_OF_CANDLE)],
    );
    party.step(
        STOKER,
        "relights the candle with a fire charge",
        &[select(CHARGE), stoker.place_on_top([2, -60, 2])],
    );
    party.step(
        STOKER,
        "carves a pumpkin",
        &[select(SHEARS), stoker.place_on_top([3, -60, -1])],
    );
    party.step(
        STOKER,
        "carves the carved pumpkin",
        &[stoker.place_on_top([3, -60, -1])],
    );
    party.step(
        STOKER,
        "stops twisting vines",
        &[stoker.place_on_top([2, -60, -2])],
    );
    party.step(
        STOKER,
        "shears the stopped vines",
        &[stoker.place_on_top([2, -60, -2])],
    );
    party.leave(STOKER);
}
