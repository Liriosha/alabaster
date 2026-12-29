use std::net::SocketAddr;

use calcite_data::Direction;
use calcite_protocol::play;

use super::interaction::{MAIN_HAND, Sequence, select, turn};
use super::party::{Party, compare_parties};
use super::placing::{HIGH, MIDDLE, NORTH, SOUTH, ground};

pub const ARCHITECT: &str = "Architect";
pub const WITNESS: &str = "Witness";

const PITCH: f32 = 45.0;

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), "design", design)
}

fn design(party: &mut Party<'_>) {
    let architect = Sequence::default();
    let stone = [1, -60, 8];
    let gate = [2, -60, 10];
    let witness = Sequence::default();
    party.join(ARCHITECT);
    party.join(WITNESS);
    party.step(
        WITNESS,
        "places glass",
        &[witness.place_on_top(ground(3, 8))],
    );
    party.step(
        ARCHITECT,
        "places a floor lever",
        &[architect.place_on_top(ground(0, 8))],
    );
    party.step(ARCHITECT, "takes stone", &[select(6)]);
    party.step(
        ARCHITECT,
        "places stone",
        &[architect.place_on_top(ground(1, 8))],
    );
    party.step(ARCHITECT, "takes a lever", &[select(0)]);
    party.step(
        ARCHITECT,
        "hangs a lever",
        &[architect.place_beside(stone, Direction::South, MIDDLE)],
    );
    party.step(ARCHITECT, "takes a button", &[select(1)]);
    party.step(
        ARCHITECT,
        "places a floor button",
        &[architect.place_on_top(stone)],
    );
    party.step(
        ARCHITECT,
        "hangs a button",
        &[architect.place_beside(stone, Direction::East, MIDDLE)],
    );
    party.step(ARCHITECT, "takes snow", &[select(2)]);
    party.step(
        ARCHITECT,
        "covers grass with snow",
        &[architect.place_on_top(ground(-1, 8))],
    );
    party.step(
        ARCHITECT,
        "piles more snow",
        &[architect.place_on_top([-1, -60, 8])],
    );
    party.step(ARCHITECT, "takes a trapdoor", &[select(3)]);
    party.step(
        ARCHITECT,
        "hangs a top trapdoor",
        &[architect.place_beside(stone, Direction::North, HIGH)],
    );
    party.step(
        ARCHITECT,
        "lays a trapdoor",
        &[architect.place_on_top(ground(-2, 7))],
    );
    party.step(
        ARCHITECT,
        "opens the trapdoor",
        &[architect.place_on_top([-2, -60, 7])],
    );
    party.step(ARCHITECT, "takes a fence gate", &[select(4)]);
    party.step(
        ARCHITECT,
        "places a gate",
        &[architect.place_on_top(ground(2, 10))],
    );
    party.step(ARCHITECT, "turns north", &turn([NORTH, PITCH], false));
    party.step(
        ARCHITECT,
        "opens the gate",
        &[architect.place_beside(gate, Direction::North, MIDDLE)],
    );
    party.step(
        ARCHITECT,
        "closes the gate",
        &[architect.place_beside(gate, Direction::North, MIDDLE)],
    );
    party.step(ARCHITECT, "turns south", &turn([SOUTH, PITCH], false));
    party.step(ARCHITECT, "takes a bed", &[select(5)]);
    party.step(
        ARCHITECT,
        "places a bed",
        &[architect.place_on_top(ground(-1, 10))],
    );
    party.step(ARCHITECT, "takes stone again", &[select(6)]);
    party.step(
        ARCHITECT,
        "uses stone in the air",
        &[architect.use_item(MAIN_HAND, [30.0, 10.0])],
    );
    party.step(
        ARCHITECT,
        "picks stone",
        &[play::pick_item_from_block(stone, false)],
    );
    party.step(
        ARCHITECT,
        "picks glass from the inventory",
        &[play::pick_item_from_block([3, -60, 8], false)],
    );
    party.step(
        ARCHITECT,
        "picks new grass",
        &[play::pick_item_from_block(ground(0, 7), true)],
    );
    party.leave(ARCHITECT);
}
