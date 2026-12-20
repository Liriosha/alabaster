use std::net::SocketAddr;

use calcite_data::{Direction, registry};
use calcite_protocol::Reader;

use super::commands::run;
use super::interaction::Sequence;
use super::join::Session;
use super::lecterns::read_books;
use super::normalize::hex;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;
use super::waits::STEP;

const SIDE: f32 = 0.5;
const PARTICLE_TYPES: &str = "minecraft:particle_type";
const NOTE: &str = "minecraft:note";
const BEFORE_SPREAD_BYTES: usize = 2 + 3 * 8;
const SPREAD_BYTES: usize = 4;

const SETUP: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamemode survival",
    "fill 4 -60 4 4 -59 4 stone",
    "tp @s 4.5 -58 4.5 0 60",
    "setblock 4 -60 6 jukebox",
    "setblock 4 -60 7 comparator[facing=north]",
    "setblock 5 -60 6 redstone_lamp",
    "setblock 2 -60 6 jukebox",
    "tick freeze",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "records",
        &[(OPERATOR, play_records)],
    )
}

pub fn masked_note(mut reader: Reader) -> Option<String> {
    let note = registry(PARTICLE_TYPES)
        .and_then(|types| types.id_of(NOTE))
        .expect("vanilla has note particles");
    if reader.varint().ok()? as usize != note {
        return None;
    }
    let head = reader.bytes(BEFORE_SPREAD_BYTES).ok()?.to_vec();
    reader.bytes(SPREAD_BYTES).ok()?;
    Some(format!(
        "note particle {} color masked {}",
        hex(&head),
        hex(reader.rest())
    ))
}

fn play_records(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    session.transcript.scattered_drops = true;
    let operator = Sequence::default();
    let (first, second) = ([4, -60, 6], [2, -60, 6]);
    run(session, SETUP);
    run(
        session,
        &["item replace entity @s weapon.mainhand with music_disc_cat 2"],
    );
    session.step(
        "plays a record",
        &[operator.place_beside(first, Direction::North, SIDE)],
        STEP,
    );
    run(session, &["tick step 3"]);
    session.step(
        "can't play a second record",
        &[operator.place_beside(first, Direction::North, SIDE)],
        STEP,
    );
    run(
        session,
        &["item replace entity @s weapon.mainhand with air"],
    );
    session.step(
        "takes the record out",
        &[operator.place_beside(first, Direction::North, SIDE)],
        STEP,
    );
    run(session, &["tick step 6"]);
    session.step(
        "finds the jukebox empty",
        &[operator.place_beside(first, Direction::North, SIDE)],
        STEP,
    );
    run(
        session,
        &["item replace entity @s weapon.mainhand with stick"],
    );
    session.step(
        "can't play a stick",
        &[operator.place_beside(second, Direction::North, SIDE)],
        STEP,
    );
    run(
        session,
        &["item replace entity @s weapon.mainhand with music_disc_13"],
    );
    session.step(
        "plays another record",
        &[operator.place_beside(second, Direction::North, SIDE)],
        STEP,
    );
    run(session, &["setblock 2 -60 6 air", "tick step 2"]);
    read_books(session, &operator);
    run(session, &["tick unfreeze"]);
}
