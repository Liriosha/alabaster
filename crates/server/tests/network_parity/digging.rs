use std::net::SocketAddr;

use calcite_data::Direction;
use calcite_protocol::play::ItemAction;

use super::interaction::{Sequence, select, single};
use super::party::{Party, compare_parties};
use super::placing::ground;

pub const MINER: &str = "Miner";
pub const CREATOR: &str = "Creator";
pub const ONLOOKER: &str = "Onlooker";

const FIRST_ICE: [i32; 3] = [2, -60, -1];
const SECOND_ICE: [i32; 3] = [2, -60, 0];
const OBSIDIAN: [i32; 3] = [2, -60, 1];
const STONE: [i32; 3] = [2, -60, 2];
const FAR: [i32; 3] = [8, -60, 0];
const CREATIVE_STONE: [i32; 3] = [2, -60, 4];
const FENCE: [i32; 3] = [3, -60, 4];
const DOOR_TOP: [i32; 3] = [1, -59, 6];
const BED_FOOT: [i32; 3] = [-1, -60, 6];
const FAST_PICKAXE: i16 = 0;
const SLOW_PICKAXE: i16 = 1;
const SHOVEL: i16 = 2;
const EMPTY_HAND: i16 = 3;
const SWORD: i16 = 4;
const CREATIVE_SWORD: i16 = 0;
const CREATIVE_HAND: i16 = 1;
const TRIDENT: i16 = 2;
const FENCES: i16 = 4;
const DOORS: i16 = 5;
const BEDS: i16 = 6;

pub fn compare_survival(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), "dig", dig_by_hand)
}

pub fn compare_creative(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties(
        (vanilla, None),
        (ours, None),
        "dig creative",
        break_instantly,
    )
}

fn dig_by_hand(party: &mut Party<'_>) {
    let miner = Sequence::default();
    let onlooker = Sequence::default();
    party.join(MINER);
    party.join(ONLOOKER);
    party.step(
        ONLOOKER,
        "places packed ice",
        &[
            onlooker.place_on_top(ground(2, -1)),
            onlooker.place_on_top(ground(2, 0)),
        ],
    );
    party.step(ONLOOKER, "takes obsidian", &[select(1)]);
    party.step(
        ONLOOKER,
        "places obsidian",
        &[onlooker.place_on_top(ground(2, 1))],
    );
    party.step(ONLOOKER, "takes stone", &[select(2)]);
    party.step(
        ONLOOKER,
        "places stone",
        &[onlooker.place_on_top(ground(2, 2))],
    );
    party.step(MINER, "insta-mines packed ice", &[miner.start(FIRST_ICE)]);
    party.step(MINER, "takes the slower pickaxe", &[select(SLOW_PICKAXE)]);
    party.step(
        MINER,
        "finishes packed ice early",
        &[miner.start(SECOND_ICE), miner.stop(SECOND_ICE)],
    );
    party.step(
        MINER,
        "gives up on obsidian",
        &[miner.start(OBSIDIAN), miner.abort(OBSIDIAN)],
    );
    party.step(MINER, "empties its hand", &[select(EMPTY_HAND)]);
    party.step(
        MINER,
        "scratches stone",
        &[miner.start(STONE), miner.abort(STONE)],
    );
    party.step(
        MINER,
        "aborts elsewhere",
        &[miner.start(STONE), miner.abort(OBSIDIAN)],
    );
    party.step(
        MINER,
        "stops elsewhere",
        &[miner.start(STONE), miner.stop(OBSIDIAN), miner.abort(STONE)],
    );
    party.step(
        MINER,
        "turns the dig",
        &[
            miner.start(STONE),
            miner.dig(ItemAction::ChangeDestroyDirection, STONE, Direction::North),
            miner.abort(STONE),
        ],
    );
    party.step(MINER, "digs air", &[miner.start(FIRST_ICE)]);
    party.step(
        MINER,
        "reaches too far",
        &[miner.start(FAR), miner.abort(FAR)],
    );
    party.step(MINER, "draws the sword", &[select(SWORD)]);
    party.step(
        MINER,
        "slashes stone",
        &[miner.start(STONE), miner.abort(STONE)],
    );
    party.step(MINER, "takes the shovel", &[select(SHOVEL)]);
    party.step(
        MINER,
        "shovels obsidian",
        &[miner.start(OBSIDIAN), miner.abort(OBSIDIAN)],
    );
    party.step(
        MINER,
        "swaps hands",
        &[single(ItemAction::SwapItemWithOffhand)],
    );
    party.step(
        MINER,
        "swaps back",
        &[single(ItemAction::SwapItemWithOffhand)],
    );
    party.step(MINER, "takes the fast pickaxe", &[select(FAST_PICKAXE)]);
    party.leave(MINER);
}

fn break_instantly(party: &mut Party<'_>) {
    let creator = Sequence::default();
    party.join(CREATOR);
    party.join(ONLOOKER);
    party.step(
        CREATOR,
        "places stone",
        &[creator.place_on_top(ground(2, 4))],
    );
    party.step(CREATOR, "takes fences", &[select(FENCES)]);
    party.step(
        CREATOR,
        "places fences",
        &[
            creator.place_on_top(ground(3, 4)),
            creator.place_on_top(ground(4, 4)),
        ],
    );
    party.step(CREATOR, "takes a door", &[select(DOORS)]);
    party.step(
        CREATOR,
        "places a door",
        &[creator.place_on_top(ground(1, 6))],
    );
    party.step(CREATOR, "takes a bed", &[select(BEDS)]);
    party.step(
        CREATOR,
        "places a bed",
        &[creator.place_on_top(ground(-1, 6))],
    );
    party.step(CREATOR, "breaks stone", &[creator.start(CREATIVE_STONE)]);
    party.step(CREATOR, "draws a sword", &[select(CREATIVE_SWORD)]);
    party.step(CREATOR, "cannot break with it", &[creator.start(FENCE)]);
    party.step(CREATOR, "takes a trident", &[select(TRIDENT)]);
    party.step(
        CREATOR,
        "cannot break with that either",
        &[creator.start(FENCE)],
    );
    party.step(CREATOR, "empties its hand", &[select(CREATIVE_HAND)]);
    party.step(CREATOR, "breaks a fence", &[creator.start(FENCE)]);
    party.step(
        CREATOR,
        "breaks a door from the top",
        &[creator.start(DOOR_TOP)],
    );
    party.step(
        CREATOR,
        "breaks a bed from the foot",
        &[creator.start(BED_FOOT)],
    );
    party.step(
        CREATOR,
        "stops and aborts nothing",
        &[creator.stop(FENCE), creator.abort(FENCE)],
    );
    party.leave(CREATOR);
}
