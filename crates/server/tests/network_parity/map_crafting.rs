use std::time::Duration;

use calcite_data::Direction;
use calcite_protocol::play::{self, ClickInput};

use super::clicks::{Click, click, container_clicks};
use super::commands::run;
use super::interaction::{MAIN_HAND, Sequence, select};
use super::join::Session;
use ClickInput::{Clone as Middle, Pickup, QuickMove};

const SETTLE: Duration = Duration::from_millis(1500);
const SCAN: Duration = Duration::from_millis(2500);
const AHEAD: [f32; 2] = [0.0, 0.0];
const SIDE: [f32; 3] = [0.0, 0.5, 0.5];
const CRAFTING_TABLE: [i32; 3] = [2, -60, -7];
const CARTOGRAPHY_TABLE: [i32; 3] = [2, -60, -9];

const SETUP: &[&str] = &[
    "forceload add 2 -7",
    "clear",
    "gamemode survival",
    "tp @s 0.5 -60 -7.5 -90 0",
    "setblock 2 -60 -7 crafting_table",
    "setblock 2 -60 -9 cartography_table",
    "item replace entity @s weapon.mainhand with map",
    "item replace entity @s inventory.0 with paper 32",
    "item replace entity @s inventory.1 with map 4",
];

const PAPER_RING: &[Click] = &[
    click("picks up paper", 10, 0, Pickup, &[], ""),
    click("paper top left", 1, 1, Pickup, &[], ""),
    click("paper top", 2, 1, Pickup, &[], ""),
    click("paper top right", 3, 1, Pickup, &[], ""),
    click("paper left", 4, 1, Pickup, &[], ""),
    click("paper right", 6, 1, Pickup, &[], ""),
    click("paper bottom left", 7, 1, Pickup, &[], ""),
    click("paper bottom", 8, 1, Pickup, &[], ""),
    click("paper bottom right", 9, 1, Pickup, &[], ""),
    click("puts the paper back", 10, 0, Pickup, &[], ""),
];

const EXTENDING: &[Click] = &[
    click("picks up the map", 37, 0, Pickup, &[], ""),
    click("puts the map in the middle", 5, 0, Pickup, &[], ""),
    click("takes the extended map", 0, 0, Pickup, &[], ""),
    click("keeps the extended map", 12, 0, Pickup, &[], ""),
];

const CLONING: &[Click] = &[
    click("picks up the extended map", 12, 0, Pickup, &[], ""),
    click("puts it in the grid", 1, 0, Pickup, &[], ""),
    click("picks up empty maps", 11, 0, Pickup, &[], ""),
    click("adds an empty map", 2, 1, Pickup, &[], ""),
    click("adds another", 3, 1, Pickup, &[], ""),
    click("puts the empty maps back", 11, 0, Pickup, &[], ""),
    click("shifts the copies out", 0, 0, QuickMove, &[], ""),
];

const SHIFT_EXTENDING: &[Click] = &[
    click("picks up the copies", 45, 0, Pickup, &[], ""),
    click("puts a copy in the middle", 5, 1, Pickup, &[], ""),
    click("puts the other copies back", 45, 0, Pickup, &[], ""),
    click("shifts the extended copy out", 0, 0, QuickMove, &[], ""),
];

const CLONING_THE_CHART: &[Click] = &[
    click("picks up the copies", 38, 0, Pickup, &[], ""),
    click("puts one on the table", 0, 1, Pickup, &[], ""),
    click("puts the copies back", 38, 0, Pickup, &[], ""),
    click("picks up paper", 3, 0, Pickup, &[], ""),
    click("puts one paper on the table", 1, 1, Pickup, &[], ""),
    click("puts the paper back", 3, 0, Pickup, &[], ""),
    click("clones the result", 2, 2, Middle, &[], ""),
    click("keeps the clone", 5, 0, Pickup, &[], ""),
];

fn open(session: &mut Session, hand: &Sequence, label: &str, table: [i32; 3]) {
    session.step(
        label,
        &[hand.click(MAIN_HAND, table, Direction::West, SIDE)],
        SETTLE,
    );
}

fn close(session: &mut Session, label: &str) {
    let container = session.transcript.container;
    session.step(label, &[play::container_close(container)], SETTLE);
}

pub fn craft(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    let hand = Sequence::default();
    run(session, SETUP);
    session.step(
        "fills a map to extend",
        &[hand.use_item(MAIN_HAND, AHEAD)],
        SETTLE,
    );
    open(session, &hand, "opens the crafting table", CRAFTING_TABLE);
    container_clicks(session, PAPER_RING);
    container_clicks(session, EXTENDING);
    container_clicks(session, CLONING);
    container_clicks(session, PAPER_RING);
    container_clicks(session, SHIFT_EXTENDING);
    close(session, "closes the crafting table");
    session.step("holds the twice extended map", &[select(7)], SCAN);
    session.step("holds the empty hand", &[select(0)], SETTLE);
    run(session, &["gamemode creative"]);
    open(
        session,
        &hand,
        "opens the cartography table",
        CARTOGRAPHY_TABLE,
    );
    container_clicks(session, CLONING_THE_CHART);
    close(session, "closes the cartography table");
    run(session, &["gamemode survival", "clear"]);
}
