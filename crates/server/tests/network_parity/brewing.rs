use std::net::SocketAddr;

use calcite_data::Direction;
use calcite_protocol::play::{self, ClickInput};

use super::clicks::{Click, click, container_clicks};
use super::commands::{run, step_ticks};
use super::interaction::{MAIN_HAND, Sequence};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;
use super::waits::STEP;
use ClickInput::{Pickup, QuickMove};

const STAND: [i32; 3] = [2, -60, 0];
const STILL: [i32; 3] = [2, -60, 2];
const SIDE: [f32; 3] = [0.0, 0.5, 0.5];

const SETUP: &[&str] = &[
    "tp @s 0.5 -60 0.5 -90 0",
    "tick freeze",
    r#"setblock 2 -60 0 brewing_stand{Items:[{Slot:0b,id:"minecraft:potion",count:1,components:{"minecraft:potion_contents":{potion:"minecraft:water"}}},{Slot:1b,id:"minecraft:potion",count:1,components:{"minecraft:potion_contents":{potion:"minecraft:water"}}}]}"#,
    r#"setblock 2 -60 2 brewing_stand{CustomName:"Still",Fuel:5,BrewTime:30,Items:[{Slot:3b,id:"minecraft:redstone",count:1}]}"#,
    "clear",
    "item replace entity @s inventory.3 with nether_wart 2",
    "item replace entity @s inventory.4 with blaze_powder 3",
    "item replace entity @s inventory.5 with gunpowder 2",
    "item replace entity @s inventory.6 with glass_bottle 2",
    "item replace entity @s inventory.7 with stick 4",
];

const HOPPERS: &[&str] = &[
    "setblock 6 -60 0 brewing_stand",
    r#"setblock 6 -59 0 hopper[facing=down]{Items:[{Slot:0b,id:"minecraft:stick",count:1},{Slot:1b,id:"minecraft:nether_wart",count:1}]}"#,
    r#"setblock 7 -60 0 hopper[facing=west]{Items:[{Slot:0b,id:"minecraft:stick",count:1},{Slot:1b,id:"minecraft:blaze_powder",count:2},{Slot:2b,id:"minecraft:potion",count:1,components:{"minecraft:potion_contents":{potion:"minecraft:water"}}}]}"#,
    "setblock 5 -60 0 comparator[facing=west]",
];

const HOPPER_CHECKS: &[&str] = &[
    "data get block 6 -60 0",
    "data get block 6 -59 0 Items",
    "data get block 7 -60 0 Items",
    "data get block 6 -61 0 Items",
];

const REMAINDER: &str = r#"setblock 6 -60 3 brewing_stand{Fuel:5,Items:[{Slot:0b,id:"minecraft:splash_potion",count:1,components:{"minecraft:potion_contents":{potion:"minecraft:water"}}},{Slot:3b,id:"minecraft:dragon_breath",count:2}]}"#;

const REMOVING: &[&str] = &[
    r#"setblock 6 -60 -6 brewing_stand{Items:[{Slot:0b,id:"minecraft:potion",count:1,components:{"minecraft:potion_contents":{potion:"minecraft:water"}}},{Slot:3b,id:"minecraft:nether_wart",count:9},{Slot:4b,id:"minecraft:blaze_powder",count:2}]}"#,
    "setblock 6 -60 -6 air destroy",
    r#"setblock 6 -60 -8 brewing_stand{Items:[{Slot:3b,id:"minecraft:redstone",count:4}]}"#,
    "setblock 6 -60 -8 stone",
];

const LOADING: &[Click] = &[
    click("shifts nether wart in", 8, 0, QuickMove, &[], ""),
    click(
        "shifts blaze powder into the fuel slot",
        9,
        0,
        QuickMove,
        &[],
        "",
    ),
    click("shifts sticks to the hotbar", 12, 0, QuickMove, &[], ""),
    click(
        "shifts a glass bottle into the last bottle slot",
        11,
        0,
        QuickMove,
        &[],
        "",
    ),
];

const TAKING: &[Click] = &[
    click("takes an awkward potion", 0, 0, Pickup, &[], ""),
    click("puts it back", 0, 0, Pickup, &[], ""),
    click("shifts the wart out", 3, 0, QuickMove, &[], ""),
    click("shifts gunpowder in", 10, 0, QuickMove, &[], ""),
];

const EMPTYING: &[Click] = &[
    click("shifts the first potion out", 0, 0, QuickMove, &[], ""),
    click("shifts it back in", 38, 0, QuickMove, &[], ""),
    click("shifts it out again", 0, 0, QuickMove, &[], ""),
    click("shifts the second potion out", 1, 0, QuickMove, &[], ""),
    click("shifts the glass bottle out", 2, 0, QuickMove, &[], ""),
    click("shifts the blaze powder out", 4, 0, QuickMove, &[], ""),
];

pub fn open(session: &mut Session, hand: &Sequence, label: &str, pos: [i32; 3]) {
    session.step(
        label,
        &[hand.click(MAIN_HAND, pos, Direction::West, SIDE)],
        STEP,
    );
}

pub fn close(session: &mut Session, label: &str) {
    let container = session.transcript.container;
    session.step(label, &[play::container_close(container)], STEP);
}

fn hoppers(session: &mut Session) {
    run(session, HOPPERS);
    step_ticks(session, 1);
    run(session, HOPPER_CHECKS);
    step_ticks(session, 20);
    run(session, HOPPER_CHECKS);
    run(
        session,
        &["data merge block 6 -60 0 {BrewTime:1}", "tick step 1"],
    );
    run(
        session,
        &["setblock 6 -61 0 hopper[facing=down]", "tick step 1"],
    );
    run(session, HOPPER_CHECKS);
    step_ticks(session, 10);
    run(session, HOPPER_CHECKS);
    run(
        session,
        &[
            REMAINDER,
            "tick step 1",
            "data merge block 6 -60 3 {BrewTime:1}",
            "tick step 1",
        ],
    );
    run(session, &["data get block 6 -60 3"]);
}

fn brewery(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    session.transcript.scattered_drops = true;
    run(session, SETUP);
    let hand = Sequence::default();
    open(session, &hand, "opens the brewing stand", STAND);
    container_clicks(session, LOADING);
    run(session, &["tick step 1"]);
    run(
        session,
        &["data merge block 2 -60 0 {BrewTime:1}", "tick step 1"],
    );
    container_clicks(session, TAKING);
    run(session, &["tick step 1"]);
    container_clicks(
        session,
        &[click("takes the gunpowder out", 3, 0, QuickMove, &[], "")],
    );
    run(session, &["tick step 1"]);
    container_clicks(session, EMPTYING);
    close(session, "closes the brewing stand");
    run(session, &["gamemode spectator"]);
    open(session, &hand, "spectates the still", STILL);
    close(session, "closes it as a spectator");
    run(session, &["gamemode survival"]);
    hoppers(session);
    run(session, REMOVING);
}

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "brewing",
        &[(OPERATOR, brewery)],
    )
}
