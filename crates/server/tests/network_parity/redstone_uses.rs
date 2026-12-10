use std::net::SocketAddr;

use calcite_data::Direction;
use calcite_protocol::play;

use super::commands::run;
use super::interaction::Sequence;
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;
use super::waits::STEP;

const MIDDLE: f32 = 0.5;
const REPEATER: [i32; 3] = [20, -60, 22];
const COMPARATOR: [i32; 3] = [21, -60, 22];
const DOT: [i32; 3] = [22, -60, 22];
const BENT: [i32; 3] = [23, -60, 22];
const ORE: [i32; 3] = [20, -60, 24];
const STRUCK_ORE: [i32; 3] = [21, -60, 24];
const EGG: [i32; 3] = [20, 319, 22];
const SETUP: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamemode survival",
    "tp @s 21.5 -60 20.5 0 50",
    "clear",
    "setblock 20 -60 22 repeater[facing=north]",
    "setblock 21 -60 22 comparator[facing=north]",
    "setblock 22 -60 22 redstone_wire",
    "setblock 23 -60 22 redstone_wire[north=side,south=side]",
    "setblock 20 -60 24 redstone_ore",
    "setblock 21 -60 24 redstone_ore",
    "setblock 20 318 22 stone",
    "setblock 20 319 22 dragon_egg",
];
const EGG_SETUP: &[&str] = &["gamemode creative", "tp @s 20.5 318 20.5 0 30"];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "redstone-uses",
        &[(OPERATOR, use_parts)],
    )
}

fn tap(session: &mut Session, hand: &Sequence, label: &str, pos: [i32; 3]) {
    session.step(
        label,
        &[hand.place_beside(pos, Direction::North, MIDDLE)],
        STEP,
    );
}

fn use_parts(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    let hand = Sequence::default();
    run(session, SETUP);
    for turn in 0..4 {
        tap(
            session,
            &hand,
            &format!("sets the repeater delay {turn}"),
            REPEATER,
        );
    }
    tap(
        session,
        &hand,
        "switches the comparator to subtract",
        COMPARATOR,
    );
    tap(session, &hand, "switches it back to compare", COMPARATOR);
    tap(session, &hand, "turns the dot into a cross", DOT);
    tap(session, &hand, "turns the cross back into a dot", DOT);
    tap(session, &hand, "leaves a bent wire alone", BENT);
    tap(session, &hand, "lights the ore by hand", ORE);
    tap(session, &hand, "taps the lit ore", ORE);
    run(
        session,
        &["item replace entity @s weapon.mainhand with stone 4"],
    );
    session.step("places stone on the ore", &[hand.place_on_top(ORE)], STEP);
    session.step(
        "lights the ore by hitting it",
        &[hand.start(STRUCK_ORE), hand.abort(STRUCK_ORE)],
        STEP,
    );
    run(
        session,
        &[
            "gamemode adventure",
            "setblock 20 -60 22 repeater[facing=north]",
        ],
    );
    tap(
        session,
        &hand,
        "can't set the repeater in adventure",
        REPEATER,
    );
    run(session, EGG_SETUP);
    session.step("takes off", &[play::player_abilities_request(true)], STEP);
    run(
        session,
        &["item replace entity @s weapon.mainhand with air"],
    );
    tap(session, &hand, "pokes the egg with nowhere to go", EGG);
}
