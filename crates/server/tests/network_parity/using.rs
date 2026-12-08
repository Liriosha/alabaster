use std::net::SocketAddr;

use calcite_protocol::play::ItemAction;

use super::interaction::{MAIN_HAND, OFF_HAND, Sequence, select, single};
use super::party::{Party, compare_parties};

pub const EATER: &str = "Eater";
pub const DINER: &str = "Diner";
const FACING: [f32; 2] = [0.0, 30.0];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), "using", raise_shields)
}

fn raise_shields(party: &mut Party<'_>) {
    let eater = Sequence::default();
    party.join(EATER);
    party.join(DINER);
    party.step(
        EATER,
        "raises a shield",
        &[eater.use_item(MAIN_HAND, FACING)],
    );
    party.step(EATER, "lowers it", &[single(ItemAction::ReleaseUseItem)]);
    party.step(
        EATER,
        "raises the offhand shield",
        &[eater.use_item(OFF_HAND, FACING)],
    );
    party.step(
        EATER,
        "lowers it too",
        &[single(ItemAction::ReleaseUseItem)],
    );
    party.step(
        EATER,
        "raises a shield again",
        &[eater.use_item(MAIN_HAND, FACING)],
    );
    party.step(
        EATER,
        "raises the other one too",
        &[eater.use_item(OFF_HAND, FACING)],
    );
    party.step(EATER, "switches to a stick", &[select(1)]);
    party.step(
        EATER,
        "uses the stick",
        &[eater.use_item(MAIN_HAND, FACING)],
    );
    party.step(
        EATER,
        "releases nothing",
        &[single(ItemAction::ReleaseUseItem)],
    );
    party.step(
        EATER,
        "raises the offhand shield",
        &[eater.use_item(OFF_HAND, FACING)],
    );
    party.step(
        EATER,
        "switches slots while using the offhand",
        &[select(2)],
    );
    party.step(
        EATER,
        "swaps hands",
        &[single(ItemAction::SwapItemWithOffhand)],
    );
    party.step(
        EATER,
        "raises the swapped shield",
        &[eater.use_item(MAIN_HAND, FACING)],
    );
    party.step(
        EATER,
        "swaps hands while using",
        &[single(ItemAction::SwapItemWithOffhand)],
    );
    party.step(
        EATER,
        "raises the shield with its sequence",
        &[eater.use_item(OFF_HAND, [45.0, 10.0])],
    );
    party.step(EATER, "keeps holding it", &[]);
    party.step(EATER, "lowers it", &[single(ItemAction::ReleaseUseItem)]);
    party.step(
        EATER,
        "raises it facing ahead",
        &[eater.use_item(OFF_HAND, FACING)],
    );
    party.step(
        EATER,
        "lowers it again",
        &[single(ItemAction::ReleaseUseItem)],
    );
    equip(party, &eater);
    party.leave(EATER);
}

fn equip(party: &mut Party<'_>, eater: &Sequence) {
    party.step(
        EATER,
        "puts on a chestplate",
        &[select(3), eater.use_item(MAIN_HAND, FACING)],
    );
    party.step(
        EATER,
        "swaps it for an elytra",
        &[select(4), eater.use_item(MAIN_HAND, FACING)],
    );
    party.step(
        EATER,
        "puts the chestplate back on",
        &[eater.use_item(MAIN_HAND, FACING)],
    );
    party.step(
        EATER,
        "puts on a helmet",
        &[select(5), eater.use_item(MAIN_HAND, FACING)],
    );
    party.step(
        EATER,
        "tries a carved pumpkin",
        &[select(6), eater.use_item(MAIN_HAND, FACING)],
    );
    party.step(
        EATER,
        "tries a saddle",
        &[select(7), eater.use_item(MAIN_HAND, FACING)],
    );
    party.step(
        EATER,
        "wears a stick from a stack",
        &[select(8), eater.use_item(MAIN_HAND, FACING)],
    );
    party.step(
        EATER,
        "wears the same stick again",
        &[eater.use_item(MAIN_HAND, FACING)],
    );
}
