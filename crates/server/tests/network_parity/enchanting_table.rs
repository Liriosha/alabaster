use std::net::SocketAddr;

use calcite_data::Direction;
use calcite_protocol::play::{self, ClickInput};

use super::containers::{click, close, command};
use super::interaction::{MAIN_HAND, SPAWN_AWAY, Sequence};
use super::party::{Party, compare_parties};
use super::placing::ground;
use super::players::OPERATOR;
use ClickInput::{Pickup, QuickMove};

pub const ENCHANTER: &str = "Enchanter";
pub const SCHOLAR: &str = "Scholar";

const ARCANA: [i32; 3] = [8, -60, 8];
const PLAIN_TABLE: [i32; 3] = [14, -60, 8];
const PATH_TO_EAST_SHELF: [i32; 2] = [9, 8];
const TOP: [f32; 3] = [0.5, 1.0, 0.5];
const FIRST_OFFER: i32 = 0;
const SECOND_OFFER: i32 = 1;
const THIRD_OFFER: i32 = 2;
const NO_OFFER: i32 = 3;
const PLACING: &[&str] = &[
    "fill 6 -60 6 10 -59 6 bookshelf",
    "fill 6 -60 7 6 -60 9 bookshelf",
    r#"setblock 8 -60 8 enchanting_table{CustomName:"Arcana"}"#,
    "setblock 10 -60 8 bookshelf",
    "setblock 14 -60 8 enchanting_table",
    SPAWN_AWAY,
];

type Clicks = &'static [(&'static str, i16, i8, ClickInput)];

const BROWSING: Clicks = &[
    ("shifts the lapis in", 2, 0, QuickMove),
    ("shifts the pickaxe in", 3, 0, QuickMove),
];

const SWAPPING: Clicks = &[
    ("shifts the pickaxe out", 0, 0, QuickMove),
    ("shifts one book in", 4, 0, QuickMove),
    ("shifts a stick at the full slot", 5, 0, QuickMove),
    ("picks the book up", 0, 0, Pickup),
    ("puts the book back", 4, 0, Pickup),
    ("shifts the enchanted sword in", 6, 0, QuickMove),
    ("shifts the sword out", 0, 0, QuickMove),
];

const RETURNING: Clicks = &[
    ("shifts the lapis back in", 30, 0, QuickMove),
    ("shifts the pickaxe back in", 37, 0, QuickMove),
];

fn clicks(party: &mut Party, actor: &str, clicks: Clicks) {
    for &(label, slot, button, input) in clicks {
        click(party, actor, label, slot, button, input);
    }
}

fn use_table(party: &mut Party, actor: &str, hand: &Sequence, label: &str, pos: [i32; 3]) {
    party.step(
        actor,
        label,
        &[hand.click(MAIN_HAND, pos, Direction::Up, TOP)],
    );
}

fn button(party: &mut Party, actor: &str, label: &str, id: i32) {
    let container = party.session(actor).transcript.container;
    party.step(actor, label, &[play::container_button_click(container, id)]);
}

fn enchanter(party: &mut Party) {
    let hand = Sequence::default();
    use_table(
        party,
        ENCHANTER,
        &hand,
        "opens Arcana among 14 bookshelves",
        ARCANA,
    );
    clicks(party, ENCHANTER, BROWSING);
    button(
        party,
        ENCHANTER,
        "lacks the lapis for the third offer",
        THIRD_OFFER,
    );
    button(
        party,
        ENCHANTER,
        "lacks the lapis for the second offer",
        SECOND_OFFER,
    );
    button(
        party,
        ENCHANTER,
        "lacks the levels for the first offer",
        FIRST_OFFER,
    );
    button(
        party,
        ENCHANTER,
        "presses a button past the offers",
        NO_OFFER,
    );
    clicks(party, ENCHANTER, SWAPPING);
    close(party, ENCHANTER, "closes Arcana");
    let [x, z] = PATH_TO_EAST_SHELF;
    party.step(
        ENCHANTER,
        "blocks the east bookshelf with stone",
        &[hand.place_on_top(ground(x, z))],
    );
    use_table(
        party,
        ENCHANTER,
        &hand,
        "opens Arcana among 13 bookshelves",
        ARCANA,
    );
    clicks(party, ENCHANTER, RETURNING);
    button(party, ENCHANTER, "enchants the pickaxe", FIRST_OFFER);
    click(
        party,
        ENCHANTER,
        "shifts the enchanted pickaxe out",
        0,
        0,
        QuickMove,
    );
    close(party, ENCHANTER, "closes Arcana again");
}

fn scholar(party: &mut Party) {
    let hand = Sequence::default();
    use_table(party, SCHOLAR, &hand, "opens a plain table", PLAIN_TABLE);
    click(party, SCHOLAR, "shifts the book in", 2, 0, QuickMove);
    button(
        party,
        SCHOLAR,
        "enchants the book without lapis",
        SECOND_OFFER,
    );
    click(
        party,
        SCHOLAR,
        "shifts the enchanted book out",
        0,
        0,
        QuickMove,
    );
    close(party, SCHOLAR, "closes the table");
}

fn enchanting(party: &mut Party) {
    party.join(OPERATOR);
    for line in PLACING {
        command(party, OPERATOR, line);
    }
    party.leave(OPERATOR);
    party.join(ENCHANTER);
    enchanter(party);
    party.leave(ENCHANTER);
    party.join(SCHOLAR);
    scholar(party);
    party.leave(SCHOLAR);
}

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), "enchanting", enchanting)
}
