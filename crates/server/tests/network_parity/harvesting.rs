use std::net::SocketAddr;

use super::drops::picks_up;
use super::interaction::{Sequence, select};
use super::party::{Party, compare_parties};
use super::placing::ground;

pub const HARVESTER: &str = "Harvester";
pub const GARDENER: &str = "Gardener";

const TARGET: [i32; 3] = [1, -60, 0];
const WALLS: [[i32; 2]; 5] = [[2, 0], [2, -1], [2, 1], [1, -1], [1, 1]];
const FLOOR: i32 = -60;
const STONE: i16 = 0;
const SNOW: i16 = 5;
const HOE: i16 = 0;
const SILK_HOE: i16 = 1;
const SHOVEL: i16 = 2;
const AXE: i16 = 3;
const HARVESTS: [(&str, i16, &str, i16); 5] = [
    ("sculk", 1, "with a hoe for experience", SILK_HOE),
    ("sculk", 1, "with a Silk Touch hoe", AXE),
    ("a melon", 2, "with a fast axe", SHOVEL),
    ("clay", 3, "with a fast shovel", SHOVEL),
    ("gravel", 4, "with a fast shovel", SHOVEL),
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), "drops", harvest)
}

fn harvest(party: &mut Party<'_>) {
    let harvester = Sequence::default();
    let gardener = Sequence::default();
    party.join(HARVESTER);
    party.join(GARDENER);
    party.scatter_drops();
    let mut walls = vec![select(STONE)];
    for [x, z] in WALLS {
        walls.push(gardener.place_on_top(ground(x, z)));
        walls.push(gardener.place_on_top([x, FLOOR, z]));
    }
    party.step(GARDENER, "walls the spot in on three sides", &walls);
    party.step(HARVESTER, "takes a hoe", &[select(HOE)]);
    for (block, block_slot, how, next_tool) in HARVESTS {
        party.step(
            GARDENER,
            &format!("places {block}"),
            &[select(block_slot), gardener.place_on_top(ground(1, 0))],
        );
        party.step_awaiting(
            HARVESTER,
            &format!("breaks {block} {how}"),
            &[harvester.start(TARGET), select(next_tool)],
            picks_up,
        );
    }
    party.step(
        GARDENER,
        "piles two snow layers",
        &[
            select(SNOW),
            gardener.place_on_top(ground(1, 0)),
            gardener.place_on_top(TARGET),
        ],
    );
    party.step_awaiting(
        HARVESTER,
        "shovels the snow",
        &[harvester.start(TARGET)],
        picks_up,
    );
    party.leave(HARVESTER);
}
