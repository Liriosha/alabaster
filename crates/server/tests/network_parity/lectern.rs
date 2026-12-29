use std::net::SocketAddr;

use calcite_data::Direction;
use calcite_protocol::play::{self, ClickInput};

use super::clicks::{click, container_clicks};
use super::commands::{run, step_ticks};
use super::interaction::{MAIN_HAND, Sequence};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;
use super::waits::STEP;

const LECTERN: [i32; 3] = [2, -60, 0];
const TOP: [f32; 3] = [0.5, 0.875, 0.5];
const PAGE_PULSE: u64 = 3;
const PREVIOUS_PAGE: i32 = 1;
const NEXT_PAGE: i32 = 2;
const TAKE_BOOK: i32 = 3;
const FIRST_PAGE_JUMP: i32 = 100;
const LAST_PAGE_JUMP: i32 = 102;

const LOADED_BOOK: &str = r#"{id:"minecraft:written_book",count:1,components:{"minecraft:written_book_content":{title:"Set",author:"Op",pages:[{text:"near ",extra:[{selector:"@p"}]},{score:{name:"@p",objective:"missing"}}]}}}"#;
const MERGED_PAGES: &str = r#"{Book:{components:{"minecraft:written_book_content":{pages:[{text:"by ",extra:[{selector:"@s"}]}],resolved:0b}}}}"#;

const SETUP: &[&str] = &[
    "tp @s 0.5 -60 0.5 -90 0",
    "tick freeze",
    "setblock 2 -60 0 lectern[facing=west]",
    "setblock 2 -62 0 redstone_lamp",
    "setblock 1 -60 0 comparator[facing=west]",
    "clear",
    r#"item replace entity @s weapon.mainhand with written_book[written_book_content={title:"Log",author:"Op",pages:["one",[{text:"by "},{selector:"@s"},{text:" at ",extra:[{selector:"@e[type=player,distance=..1]"}]}],"three"]}]"#,
    "item replace entity @s hotbar.1 with writable_book[writable_book_content={pages:[\"draft\"]}]",
    "item replace entity @s hotbar.2 with stick",
];

fn use_lectern(session: &mut Session, hand: &Sequence, label: &str) {
    session.step(
        label,
        &[hand.click(MAIN_HAND, LECTERN, Direction::Up, TOP)],
        STEP,
    );
}

fn button(session: &mut Session, label: &str, id: i32) {
    let container = session.transcript.container;
    session.step(label, &[play::container_button_click(container, id)], STEP);
}

fn select(session: &mut Session, label: &str, slot: i16) {
    session.step(label, &[play::set_carried_item(slot)], STEP);
}

fn reading(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    session.transcript.scattered_drops = true;
    run(session, SETUP);
    let hand = Sequence::default();
    select(session, "holds the stick", 2);
    use_lectern(session, &hand, "uses the empty lectern with a stick");
    select(session, "holds nothing", 3);
    use_lectern(session, &hand, "uses the empty lectern with an empty hand");
    select(session, "holds the written book", 0);
    use_lectern(session, &hand, "puts the written book on");
    run(session, &["data get block 2 -60 0"]);
    step_ticks(session, 1);
    select(session, "holds the stick", 2);
    use_lectern(session, &hand, "opens the lectern with a stick");
    button(session, "turns to the next page", NEXT_PAGE);
    step_ticks(session, PAGE_PULSE);
    button(session, "jumps to the last page", LAST_PAGE_JUMP);
    button(session, "turns past the last page", NEXT_PAGE);
    step_ticks(session, PAGE_PULSE);
    button(session, "turns back a page", PREVIOUS_PAGE);
    button(session, "jumps to the first page", FIRST_PAGE_JUMP);
    button(session, "presses an unknown button", 7);
    step_ticks(session, PAGE_PULSE);
    run(session, &["data get block 2 -60 0"]);
    button(session, "takes the book", TAKE_BOOK);
    step_ticks(session, 1);
    select(session, "holds the writable book", 1);
    use_lectern(session, &hand, "puts the writable book on");
    run(session, &["gamemode adventure"]);
    use_lectern(session, &hand, "opens the lectern in adventure mode");
    button(
        session,
        "tries to take the book in adventure mode",
        TAKE_BOOK,
    );
    container_clicks(
        session,
        &[click(
            "picks the book out of its slot in adventure mode",
            0,
            0,
            ClickInput::Pickup,
            &[(0, "")],
            "",
        )],
    );
    step_ticks(session, 1);
    run(
        session,
        &["data get block 2 -60 0", "clear @s writable_book"],
    );
    run(session, &["gamemode survival", "setblock 2 -60 0 air"]);
    step_ticks(session, 1);
    run(
        session,
        &[
            &format!("setblock 4 -60 0 lectern[facing=west,has_book=true]{{Book:{LOADED_BOOK}}}"),
            "data get block 4 -60 0 Book",
        ],
    );
    run(
        session,
        &[
            &format!("data merge block 4 -60 0 {MERGED_PAGES}"),
            "data get block 4 -60 0 Book",
            "setblock 4 -60 0 air",
        ],
    );
}

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "lectern",
        &[(OPERATOR, reading)],
    )
}
