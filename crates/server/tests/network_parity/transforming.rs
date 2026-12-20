use std::net::SocketAddr;

use calcite_protocol::play::{self, ItemAction};

use super::interaction::{Sequence, select, single};
use super::party::{Party, compare_parties};
use super::placing::ground;

pub const FARMER: &str = "Farmer";
pub const NEIGHBOR: &str = "Neighbor";
const BLOCKS: [(i16, [i32; 2]); 7] = [
    (0, [1, 1]),
    (1, [3, 0]),
    (2, [2, -1]),
    (3, [3, -1]),
    (4, [2, 2]),
    (5, [1, 2]),
    (6, [3, -2]),
];

const HOE: i16 = 0;
const SHOVEL: i16 = 1;
const AXE: i16 = 2;
const HONEYCOMB: i16 = 3;
const WORN_HOE: i16 = 4;
const SHIELD: i16 = 5;
const NEIGHBOR_AXE: i16 = 7;
const NEIGHBOR_HONEYCOMB: i16 = 8;

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), "transforming", transform)
}

fn transform(party: &mut Party<'_>) {
    let farmer = Sequence::default();
    let neighbor = Sequence::default();
    party.join(FARMER);
    party.join(NEIGHBOR);
    party.scatter_drops();
    let build: Vec<Vec<u8>> = BLOCKS
        .iter()
        .flat_map(|&(slot, [x, z])| [select(slot), neighbor.place_on_top(ground(x, z))])
        .collect();
    party.step(NEIGHBOR, "builds the blocks to work on", &build);
    party.step(
        FARMER,
        "tills grass",
        &[select(HOE), farmer.place_on_top(ground(1, 0))],
    );
    party.step(
        FARMER,
        "tills coarse dirt",
        &[farmer.place_on_top([1, -60, 1])],
    );
    party.step(
        FARMER,
        "tills rooted dirt",
        &[farmer.place_on_top([3, -60, 0])],
    );
    party.step(
        FARMER,
        "tries to till a log",
        &[farmer.place_on_top([2, -60, -1])],
    );
    party.step(
        FARMER,
        "flattens grass into a path",
        &[select(SHOVEL), farmer.place_on_top(ground(1, -1))],
    );
    party.step(
        FARMER,
        "flattens the path again",
        &[farmer.place_on_top(ground(1, -1))],
    );
    party.step(
        FARMER,
        "strips an oak log",
        &[select(AXE), farmer.place_on_top([2, -60, -1])],
    );
    party.step(
        FARMER,
        "scrapes oxidized copper",
        &[farmer.place_on_top([3, -60, -1])],
    );
    party.step(FARMER, "removes wax", &[farmer.place_on_top([2, -60, 2])]);
    party.step(
        FARMER,
        "waxes copper",
        &[select(HONEYCOMB), farmer.place_on_top([1, -60, 2])],
    );
    party.step(
        FARMER,
        "waxes it again",
        &[farmer.place_on_top([1, -60, 2])],
    );
    party.step(
        FARMER,
        "raises a shield in the offhand",
        &[
            select(SHIELD),
            single(ItemAction::SwapItemWithOffhand),
            select(AXE),
        ],
    );
    party.step(
        FARMER,
        "can't strip behind the shield",
        &[farmer.place_on_top([3, -60, -2])],
    );
    party.step(
        FARMER,
        "sneaks",
        &[play::player_input(true), play::client_tick_end()],
    );
    party.step(
        FARMER,
        "strips a birch log while sneaking",
        &[farmer.place_on_top([3, -60, -2])],
    );
    party.step(
        FARMER,
        "stands up",
        &[play::player_input(false), play::client_tick_end()],
    );
    party.step(
        FARMER,
        "breaks a worn hoe",
        &[select(WORN_HOE), farmer.place_on_top(ground(1, -2))],
    );
    party.step(
        NEIGHBOR,
        "scrapes in creative",
        &[select(NEIGHBOR_AXE), neighbor.place_on_top([3, -60, -1])],
    );
    party.step(
        NEIGHBOR,
        "waxes in creative",
        &[
            select(NEIGHBOR_HONEYCOMB),
            neighbor.place_on_top([2, -60, 2]),
        ],
    );
    party.leave(FARMER);
}
