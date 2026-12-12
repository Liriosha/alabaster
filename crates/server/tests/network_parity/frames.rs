use calcite_data::Direction;

use super::commands::run;
use super::interaction::Sequence;
use super::join::Session;
use super::waits::STEP;

const FRAMES: &[&str] = &[
    "fill 9 -60 9 11 -60 9 end_portal_frame[facing=south,eye=true]",
    "fill 9 -60 13 11 -60 13 end_portal_frame[facing=north,eye=true]",
    "fill 8 -60 10 8 -60 12 end_portal_frame[facing=east,eye=true]",
    "fill 12 -60 10 12 -60 12 end_portal_frame[facing=west,eye=true]",
    "setblock 10 -60 13 end_portal_frame[facing=north]",
    "tp @s 10.5 -60 15.5 180 60",
];

pub fn open_portal(session: &mut Session, operator: &Sequence) {
    let (last, filled) = ([10, -60, 13], [9, -60, 13]);
    run(session, FRAMES);
    run(
        session,
        &["item replace entity @s weapon.mainhand with ender_eye 2"],
    );
    session.step(
        "can't fill a full frame",
        &[operator.place_on_top(filled)],
        STEP,
    );
    session.step("fills the last frame", &[operator.place_on_top(last)], STEP);
}

pub fn flip_bulbs(session: &mut Session) {
    run(
        session,
        &[
            "setblock 8 -60 16 copper_bulb",
            "setblock 7 -60 16 comparator[facing=east]",
            "setblock 9 -60 16 redstone_block",
            "data get block 7 -60 16 OutputSignal",
            "setblock 9 -60 16 air",
            "setblock 9 -60 16 redstone_block",
            "setblock 9 -60 16 air",
            "setblock 8 -60 17 redstone_block",
            "setblock 8 -60 18 oxidized_copper_bulb[powered=true]",
            "setblock 8 -60 17 air",
            "data get block 7 -60 16 OutputSignal",
        ],
    );
}

pub fn uproot_seagrass(session: &mut Session) {
    run(
        session,
        &[
            "setblock 12 -61 20 seagrass",
            "setblock 12 -60 20 stone",
            "setblock 12 -62 20 air",
        ],
    );
}

pub fn stack_candles(session: &mut Session, operator: &Sequence) {
    let (ground, candle) = ([6, -61, 15], [6, -60, 15]);
    run(
        session,
        &["item replace entity @s weapon.mainhand with red_candle 5"],
    );
    session.step("places a candle", &[operator.place_on_top(ground)], STEP);
    for label in [
        "adds a second candle",
        "adds a third candle",
        "adds a fourth candle",
        "can't add a fifth",
    ] {
        session.step(label, &[operator.place_on_top(candle)], STEP);
    }
    session.step(
        "places a candle beside",
        &[operator.place_beside(candle, Direction::West, 0.5)],
        STEP,
    );
}
