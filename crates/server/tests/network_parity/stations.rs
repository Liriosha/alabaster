use std::net::SocketAddr;

use calcite_data::Direction;
use calcite_protocol::play::{self, ClickInput};

use super::clicks::{Click, click, container_clicks};
use super::commands::run;
use super::interaction::{MAIN_HAND, Sequence};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;
use super::waits::STEP;
use ClickInput::{Pickup, QuickMove};

const STONECUTTER: [i32; 3] = [2, -60, 2];
const SMITHING_TABLE: [i32; 3] = [2, -60, -2];
const GRINDSTONE: [i32; 3] = [1, -60, 0];
const ANVIL: [i32; 3] = [-2, -60, 0];
const LOOM: [i32; 3] = [-2, -60, 2];
const CARTOGRAPHY_TABLE: [i32; 3] = [-2, -60, -2];
const SIDE: [f32; 3] = [0.0, 0.5, 0.5];

const SETUP: &[&str] = &[
    "tp @s 0.5 -60 0.5 -90 0",
    "setblock 2 -60 2 stonecutter",
    "setblock 2 -60 -2 smithing_table",
    "setblock 1 -60 0 grindstone[face=floor,facing=west]",
    "setblock -2 -60 0 anvil[facing=west]",
    "setblock -2 -60 2 loom",
    "setblock -2 -60 -2 cartography_table",
    "clear",
    "item replace entity @s inventory.0 with stone 10",
    "item replace entity @s inventory.1 with netherite_upgrade_smithing_template",
    "item replace entity @s inventory.2 with diamond_sword",
    "item replace entity @s inventory.3 with netherite_ingot 2",
    "item replace entity @s inventory.4 with iron_sword[damage=100,enchantments={sharpness:1}]",
    "item replace entity @s inventory.5 with iron_sword[damage=50,enchantments={sharpness:1}]",
    "item replace entity @s inventory.6 with iron_ingot 4",
    "item replace entity @s inventory.7 with coast_armor_trim_smithing_template",
    "item replace entity @s inventory.8 with iron_chestplate",
    "item replace entity @s inventory.9 with gold_ingot",
    "item replace entity @s inventory.10 with iron_sword[enchantments={sharpness:1}]",
    "item replace entity @s inventory.11 with iron_sword[damage=10,repair_cost=39]",
    "item replace entity @s inventory.23 with white_banner",
    "item replace entity @s inventory.24 with red_dye 2",
    "item replace entity @s inventory.25 with creeper_banner_pattern",
    "item replace entity @s inventory.26 with filled_map[map_id=3]",
    "item replace entity @s hotbar.8 with paper 2",
];

const WEAVING: &[Click] = &[
    click("shifts the banner in", 27, 0, QuickMove, &[], ""),
    click("shifts dye in", 28, 0, QuickMove, &[], ""),
];

const MAPPING: &[Click] = &[
    click("shifts the map in", 29, 0, QuickMove, &[], ""),
    click("shifts paper in", 38, 0, QuickMove, &[], ""),
];

const CUTTING: &[Click] = &[click("shifts stone in", 2, 0, QuickMove, &[], "")];

const SMITHING: &[Click] = &[
    click("shifts the upgrade template in", 5, 0, QuickMove, &[], ""),
    click("shifts the diamond sword in", 6, 0, QuickMove, &[], ""),
    click("shifts netherite in", 7, 0, QuickMove, &[], ""),
    click("takes the netherite sword", 3, 0, Pickup, &[], ""),
    click("puts the netherite sword away", 20, 0, Pickup, &[], ""),
    click("shifts the trim template in", 11, 0, QuickMove, &[], ""),
    click("shifts the chestplate in", 12, 0, QuickMove, &[], ""),
    click("shifts the netherite out", 2, 0, QuickMove, &[], ""),
    click("shifts gold in", 13, 0, QuickMove, &[], ""),
    click(
        "shifts the trimmed chestplate out",
        3,
        0,
        QuickMove,
        &[],
        "",
    ),
];

const GRINDING: &[Click] = &[
    click("shifts the enchanted sword in", 7, 0, QuickMove, &[], ""),
    click("takes the plain sword", 2, 0, Pickup, &[], ""),
    click("puts the plain sword away", 25, 0, Pickup, &[], ""),
];

const REPAIRING: &[Click] = &[click("shifts the worn sword in", 8, 0, QuickMove, &[], "")];

fn open(session: &mut Session, hand: &Sequence, label: &str, pos: [i32; 3]) {
    session.step(
        label,
        &[hand.click(MAIN_HAND, pos, Direction::Up, SIDE)],
        STEP,
    );
}

fn close(session: &mut Session, label: &str) {
    let container = session.transcript.container;
    session.step(label, &[play::container_close(container)], STEP);
}

fn button(session: &mut Session, label: &str, id: i32) {
    let container = session.transcript.container;
    session.step(label, &[play::container_button_click(container, id)], STEP);
}

fn rename(session: &mut Session, label: &str, name: &str) {
    session.step(label, &[play::rename_item(name)], STEP);
}

fn stonecutter(session: &mut Session, hand: &Sequence) {
    open(session, hand, "opens the stonecutter", STONECUTTER);
    container_clicks(session, CUTTING);
    button(session, "picks the third recipe", 2);
    container_clicks(
        session,
        &[
            click("takes a cut", 1, 0, Pickup, &[], ""),
            click("puts it away", 20, 0, Pickup, &[], ""),
        ],
    );
    button(session, "picks the third recipe again", 2);
    button(session, "picks a recipe out of range", 99);
    button(session, "picks the first recipe", 0);
    container_clicks(
        session,
        &[click("shifts every cut out", 1, 0, QuickMove, &[], "")],
    );
    close(session, "closes the stonecutter");
}

fn anvil(session: &mut Session, hand: &Sequence) {
    open(session, hand, "opens the anvil", ANVIL);
    container_clicks(session, REPAIRING);
    rename(session, "names it Blade", "Blade");
    container_clicks(session, &[click("can't afford it", 2, 0, Pickup, &[], "")]);
    container_clicks(
        session,
        &[click("shifts iron in", 9, 0, QuickMove, &[], "")],
    );
    run(session, &["gamemode creative"]);
    container_clicks(
        session,
        &[
            click("takes the repaired blade", 2, 0, Pickup, &[], ""),
            click("puts the blade back", 0, 0, Pickup, &[], ""),
        ],
    );
    container_clicks(
        session,
        &[click(
            "shifts the other sword in",
            13,
            0,
            QuickMove,
            &[],
            "",
        )],
    );
    container_clicks(
        session,
        &[
            click("takes the merged blade", 2, 0, Pickup, &[], ""),
            click("puts it away", 24, 0, Pickup, &[], ""),
        ],
    );
    run(session, &["gamemode survival"]);
    container_clicks(
        session,
        &[
            click("shifts the iron out", 1, 0, QuickMove, &[], ""),
            click("shifts the costly sword in", 14, 0, QuickMove, &[], ""),
        ],
    );
    container_clicks(
        session,
        &[click("shifts iron back in", 9, 0, QuickMove, &[], "")],
    );
    rename(session, "clears the name", "");
    container_clicks(
        session,
        &[
            click("shifts the costly sword out", 0, 0, QuickMove, &[], ""),
            click("shifts the iron out", 1, 0, QuickMove, &[], ""),
        ],
    );
    run(
        session,
        &["item replace entity @s inventory.20 with player_head[profile=\"Notch\"]"],
    );
    container_clicks(
        session,
        &[click("shifts the head in", 23, 0, QuickMove, &[], "")],
    );
    rename(
        session,
        "names it what its translated name reads",
        "Notch's Head",
    );
    rename(session, "names it something else", "Notch's Hat");
    close(session, "closes the anvil");
}

fn workshop(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    session.transcript.scattered_drops = true;
    run(session, SETUP);
    let hand = Sequence::default();
    open(session, &hand, "opens the loom", LOOM);
    container_clicks(session, WEAVING);
    button(session, "picks the fourth pattern", 3);
    container_clicks(
        session,
        &[
            click("takes the banner", 3, 0, Pickup, &[], ""),
            click("puts it on the hotbar", 31, 0, Pickup, &[], ""),
        ],
    );
    container_clicks(
        session,
        &[click(
            "shifts the creeper pattern in",
            29,
            0,
            QuickMove,
            &[],
            "",
        )],
    );
    close(session, "closes the loom");
    open(
        session,
        &hand,
        "opens the cartography table",
        CARTOGRAPHY_TABLE,
    );
    container_clicks(session, MAPPING);
    close(session, "closes the cartography table");
    stonecutter(session, &hand);
    open(session, &hand, "opens the smithing table", SMITHING_TABLE);
    container_clicks(session, SMITHING);
    close(session, "closes the smithing table");
    open(session, &hand, "opens the grindstone", GRINDSTONE);
    container_clicks(session, GRINDING);
    close(session, "closes the grindstone");
    anvil(session, &hand);
}

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "stations",
        &[(OPERATOR, workshop)],
    )
}
