use std::net::SocketAddr;

use calcite_data::Direction;

use super::commands::run;
use super::interaction::{MAIN_HAND, Sequence};
use super::join::Session;
use super::placement::{SETUP, ground, hold, place};
use super::players::OPERATOR;
use super::scenario::compare_scenarios;
use super::waits::STEP;

const LEFT: f32 = 0.8;
const MIDDLE: f32 = 0.5;
const RIGHT: f32 = 0.2;
const HOTBAR: &[&str] = &[
    "item replace entity @s hotbar.0 with apple",
    "item replace entity @s hotbar.1 with stick 3",
    "item replace entity @s hotbar.3 with bread",
    "item replace entity @s hotbar.4 with oak_log 5",
    "item replace entity @s hotbar.6 with diamond",
    "item replace entity @s hotbar.8 with bone",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "shelves",
        &[(OPERATOR, use_shelves)],
    )
}

fn front(session: &mut Session, hand: &Sequence, label: &str, x: i32, across: f32) {
    let shelf = [x, -60, 2];
    session.step(
        &format!("{label} on {shelf:?} at {across}"),
        &[hand.click(MAIN_HAND, shelf, Direction::North, [across, MIDDLE, 0.0])],
        STEP,
    );
}

fn use_shelves(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    session.transcript.scattered_drops = true;
    let hand = Sequence::default();
    run(session, SETUP);
    run(session, &["setblock 0 -60 3 comparator[facing=north]"]);
    for x in -1..=1 {
        place(session, &hand, "oak_shelf", ground(x, 2));
    }
    hold(session, "apple");
    front(session, &hand, "puts an apple", 0, LEFT);
    hold(session, "stick");
    front(session, &hand, "swaps a stick for the apple", 0, LEFT);
    hold(session, "air");
    front(session, &hand, "takes the stick", 0, LEFT);
    front(session, &hand, "finds nothing", 0, LEFT);
    hold(session, "emerald");
    front(session, &hand, "puts an emerald", 0, RIGHT);
    front(session, &hand, "puts it in the middle", 0, MIDDLE);
    session.step(
        "clicks the shelf's top",
        &[hand.place_on_top([0, -60, 2])],
        STEP,
    );
    run(session, &["gamemode survival"]);
    hold(session, "gold_ingot");
    front(session, &hand, "puts gold as a survivor", 1, MIDDLE);
    run(session, &["gamemode creative"]);
    run(
        session,
        &[
            "setblock -1 -61 2 redstone_block",
            "setblock 0 -61 2 redstone_block",
            "setblock 1 -61 2 redstone_block",
        ],
    );
    run(session, HOTBAR);
    front(session, &hand, "swaps the hotbar", 0, MIDDLE);
    front(session, &hand, "swaps it back", 1, LEFT);
    run(session, &["setblock 1 -61 2 grass_block"]);
    front(session, &hand, "swaps two shelves", 0, MIDDLE);
    run(
        session,
        &[
            "fill -1 -61 2 1 -61 2 grass_block",
            "fill -1 -60 1 1 -60 3 air",
            "kill @e[type=item]",
        ],
    );
}
