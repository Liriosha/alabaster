use std::net::SocketAddr;
use std::time::Duration;

use calcite_data::Direction;

use super::commands::run;
use super::interaction::Sequence;
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;
use super::waits::{SCHEDULED, STEP};

const SIDE: f32 = 0.5;
const LAYERS_TO_FULL: usize = 6;
const HOPPING: Duration = Duration::from_secs(7);
const SETTLING: Duration = Duration::from_secs(2);
const HOPPERS: &[&str] = &[
    "setblock 8 -60 10 composter",
    "setblock 8 -61 10 hopper",
    "setblock 8 -59 10 hopper[facing=down]{Items:[{Slot:0b,id:\"minecraft:pumpkin_pie\",count:7},{Slot:1b,id:\"minecraft:stick\",count:1}]}",
    "setblock 10 -59 10 hopper[facing=south]{Items:[{Slot:0b,id:\"minecraft:pumpkin_pie\",count:1}]}",
    "setblock 10 -59 11 composter",
];
const NO_ROOM: &[&str] = &[
    "setblock 12 -60 10 composter[level=8]",
    "setblock 12 -61 10 hopper{Items:[{Slot:0b,id:\"minecraft:stone\",count:1},{Slot:1b,id:\"minecraft:dirt\",count:1},{Slot:2b,id:\"minecraft:stick\",count:1},{Slot:3b,id:\"minecraft:apple\",count:1},{Slot:4b,id:\"minecraft:sand\",count:1}]}",
];

const SETUP: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamemode survival",
    "fill 4 -60 4 4 -59 4 stone",
    "tp @s 4.5 -58 4.5 0 60",
    "setblock 4 -60 6 composter",
    "item replace entity @s weapon.mainhand with wheat_seeds 2",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "composters",
        &[(OPERATOR, compost)],
    )
}

fn compost(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    session.transcript.scattered_drops = true;
    let operator = Sequence::default();
    let first = [4, -60, 6];
    let second = [2, -60, 6];
    run(session, SETUP);
    session.step(
        "composts a seed",
        &[operator.place_beside(first, Direction::North, SIDE)],
        STEP,
    );
    run(
        session,
        &["item replace entity @s weapon.mainhand with pumpkin_pie 7"],
    );
    for _ in 0..LAYERS_TO_FULL {
        session.step(
            "adds a layer",
            &[operator.place_beside(first, Direction::North, SIDE)],
            STEP,
        );
    }
    session.awaited("the compost gets ready", SCHEDULED);
    run(session, &["tick freeze"]);
    session.step(
        "takes bone meal holding a pie",
        &[operator.place_beside(first, Direction::North, SIDE)],
        STEP,
    );
    run(session, &["setblock 2 -60 6 composter[level=7]"]);
    session.step(
        "fills a full composter",
        &[operator.place_beside(second, Direction::North, SIDE)],
        STEP,
    );
    run(
        session,
        &[
            "setblock 2 -60 6 composter[level=8]",
            "item replace entity @s weapon.mainhand with air",
        ],
    );
    session.step(
        "takes bone meal by hand",
        &[operator.place_beside(second, Direction::North, SIDE)],
        STEP,
    );
    session.step(
        "finds the composter empty",
        &[operator.place_beside(second, Direction::North, SIDE)],
        STEP,
    );
    run(
        session,
        &["item replace entity @s weapon.mainhand with stick"],
    );
    session.step(
        "can't compost a stick",
        &[operator.place_beside(first, Direction::North, SIDE)],
        STEP,
    );
    run(session, &["kill @e[type=item]"]);
    run(session, &["tick unfreeze"]);
    run(
        session,
        &[
            "gamemode creative",
            "item replace entity @s weapon.mainhand with cake",
        ],
    );
    session.step(
        "composts a cake in creative",
        &[operator.place_beside(first, Direction::North, SIDE)],
        STEP,
    );
    run(session, HOPPERS);
    session.listen(
        "hoppers fill a composter, take its bone meal and can't feed it from the side",
        HOPPING,
    );
    run(session, NO_ROOM);
    session.listen(
        "a hopper with no room empties the composter anyway",
        SETTLING,
    );
    run(session, &["setblock 14 -60 12 composter[level=7]"]);
    session.listen("a composter set full gets ready", SETTLING);
}
