use std::net::SocketAddr;

use super::combat::command;
use super::interaction::{MAIN_HAND, OFF_HAND, Sequence, select};
use super::party::{Party, compare_parties};
use super::players::OPERATOR;
use super::signs::SCRIBE;

pub const GROUP: &str = "books";

const FACING: [f32; 2] = [0.0, 10.0];
const LONG_PAGE_TEXT: usize = 32600;
const HUGE_PAGE_QUOTES: usize = 17000;
const SCORES: [&str; 2] = [
    "scoreboard objectives add pages dummy",
    "scoreboard players set Scribe pages 7",
];
const GIFTS: [&str; 7] = [
    "give Scribe written_book[written_book_content={title:\"Notes\",author:\"Op\",pages:[\"plain\",{score:{name:\"Scribe\",objective:\"pages\"}},{selector:\"@a\"}]}]",
    "give Scribe writable_book",
    "give Scribe knowledge_book[recipes=[\"minecraft:oak_planks\",\"stick\"]]",
    "give Scribe knowledge_book",
    "give Scribe knowledge_book[recipes=[\"minecraft:missing\"]]",
    "give Scribe written_book",
    "item replace entity Scribe weapon.offhand with written_book[written_book_content={title:\"Left\",author:\"Op\",pages:[{raw:\"raw\",filtered:{score:{name:\"Scribe\",objective:\"pages\"}}}]}]",
];
const SELECTOR_BOOK: &str = "give Operator written_book[written_book_content={title:\"Roll\",author:\"Op\",pages:[{selector:\"@a\"},{nbt:\"SelectedItemSlot\",entity:\"@s\"}]}]";

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), GROUP, read)
}

fn read(party: &mut Party<'_>) {
    let scribe = Sequence::default();
    let operator = Sequence::default();
    party.join(OPERATOR);
    command(party, OPERATOR, &SCORES);
    party.join(SCRIBE);
    for gift in GIFTS {
        command(party, OPERATOR, &[gift]);
    }
    party.step(
        SCRIBE,
        "opens the written book",
        &[scribe.use_item(MAIN_HAND, FACING)],
    );
    party.step(
        SCRIBE,
        "opens it again",
        &[scribe.use_item(MAIN_HAND, FACING)],
    );
    party.step(
        SCRIBE,
        "opens the book in the other hand",
        &[scribe.use_item(OFF_HAND, FACING)],
    );
    party.step(
        SCRIBE,
        "opens the writable book",
        &[select(1), scribe.use_item(MAIN_HAND, FACING)],
    );
    party.step(
        SCRIBE,
        "reads a knowledge book",
        &[select(2), scribe.use_item(MAIN_HAND, FACING)],
    );
    party.step(
        SCRIBE,
        "reads an empty knowledge book",
        &[select(3), scribe.use_item(MAIN_HAND, FACING)],
    );
    party.step(
        SCRIBE,
        "reads a knowledge book of a missing recipe",
        &[select(4), scribe.use_item(MAIN_HAND, FACING)],
    );
    party.step(
        SCRIBE,
        "opens a written book without content",
        &[select(5), scribe.use_item(MAIN_HAND, FACING)],
    );
    party.leave(SCRIBE);
    command(party, OPERATOR, &[SELECTOR_BOOK]);
    party.step(
        OPERATOR,
        "opens a book of selectors",
        &[operator.use_item(MAIN_HAND, FACING)],
    );
    command(party, OPERATOR, &["data get entity Operator SelectedItem"]);
    let long_page = format!(
        "give Operator written_book[written_book_content={{title:\"Long\",author:\"Op\",pages:[{{text:\"{}\",extra:[{{selector:\"@a\"}}]}}]}}]",
        "a".repeat(LONG_PAGE_TEXT)
    );
    command(party, OPERATOR, &[&long_page]);
    party.step(
        OPERATOR,
        "opens a book whose page grows too long",
        &[select(1), operator.use_item(MAIN_HAND, FACING)],
    );
    command(
        party,
        OPERATOR,
        &[
            "data get entity Operator Inventory[{Slot:1b}].components.\"minecraft:written_book_content\".resolved",
        ],
    );
    let huge_page = format!(
        "give Operator written_book[written_book_content={{title:\"Huge\",author:\"Op\",pages:['{}']}}]",
        "\"".repeat(HUGE_PAGE_QUOTES)
    );
    command(party, OPERATOR, &[&huge_page]);
    party.leave(OPERATOR);
}
