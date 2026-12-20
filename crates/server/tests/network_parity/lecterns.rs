use calcite_data::Direction;

use super::commands::run;
use super::interaction::Sequence;
use super::join::Session;
use super::waits::STEP;

const SIDE: f32 = 0.5;
const THREE_PAGES: &str =
    "writable_book[writable_book_content={pages:[\"one\",\"two\",\"three\"]}]";

const SETUP: &[&str] = &[
    "setblock 6 -60 6 lectern[facing=north]",
    "setblock 6 -60 7 comparator[facing=north]",
    "setblock 8 -60 6 lectern[facing=east]",
    "setblock 8 -60 7 comparator[facing=north]",
];

pub fn read_books(session: &mut Session, operator: &Sequence) {
    let (first, second) = ([6, -60, 6], [8, -60, 6]);
    run(session, SETUP);
    run(
        session,
        &["item replace entity @s weapon.mainhand with writable_book 2"],
    );
    session.step(
        "puts a book on a lectern",
        &[operator.place_beside(first, Direction::North, SIDE)],
        STEP,
    );
    session.step(
        "can't put another",
        &[operator.place_beside(first, Direction::North, SIDE)],
        STEP,
    );
    run(
        session,
        &[&format!(
            "item replace entity @s weapon.mainhand with {THREE_PAGES}"
        )],
    );
    session.step(
        "puts a longer book on a lectern",
        &[operator.place_beside(second, Direction::North, SIDE)],
        STEP,
    );
    run(
        session,
        &["item replace entity @s weapon.mainhand with stick"],
    );
    session.step(
        "can't put a stick",
        &[operator.place_beside(first, Direction::North, SIDE)],
        STEP,
    );
    run(
        session,
        &[
            "tick step 4",
            "setblock 6 -60 6 air",
            "setblock 8 -60 6 air destroy",
            "tick step 4",
        ],
    );
}
