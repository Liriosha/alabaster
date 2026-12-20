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

const CRAFTER: [i32; 3] = [2, -60, 0];
const SIDE: [f32; 3] = [0.0, 0.5, 0.5];
const CRAFT_TICKS: u64 = 12;

const SETUP: &[&str] = &[
    "tp @s 0.5 -60 0.5 -90 0",
    "tick freeze",
    r#"setblock 2 -60 0 crafter[orientation=east_up]{Items:[{Slot:0b,id:"minecraft:oak_planks",count:2},{Slot:3b,id:"minecraft:oak_planks",count:2}]}"#,
    "setblock 3 -60 0 chest[facing=west]",
    "setblock 1 -60 0 comparator[facing=west]",
    r#"setblock 2 -60 -2 crafter[orientation=south_up]{Items:[{Slot:4b,id:"minecraft:dirt",count:1}]}"#,
    r#"setblock 2 -60 3 crafter[orientation=east_up]{Items:[{Slot:4b,id:"minecraft:honey_bottle",count:2}]}"#,
    r#"setblock 2 -59 3 hopper[facing=down]{Items:[{Slot:0b,id:"minecraft:honey_bottle",count:3}]}"#,
    "clear",
    "item replace entity @s inventory.0 with oak_planks 5",
    "item replace entity @s inventory.1 with stick 2",
];

const SMALLEST_STACKS: &[&str] = &[
    r#"setblock 5 -60 6 crafter[orientation=up_north]{disabled_slots:[I;3,4,5,6,7,8],Items:[{Slot:0b,id:"minecraft:stone",count:3},{Slot:1b,id:"minecraft:stone",count:1},{Slot:2b,id:"minecraft:stone",count:2}]}"#,
    r#"setblock 5 -59 6 hopper[facing=down]{Items:[{Slot:0b,id:"minecraft:stone",count:3}]}"#,
];
const FEED_TICKS: u64 = 40;

const LOADING: &[Click] = &[
    click("shifts planks into the grid", 9, 0, QuickMove, &[], ""),
    click("tries to pick up the preview", 45, 0, Pickup, &[], ""),
    click("picks up the sticks", 10, 0, Pickup, &[], ""),
    click(
        "tries to put a stick in the disabled slot",
        8,
        1,
        Pickup,
        &[],
        "",
    ),
    click("puts a stick in the middle", 4, 1, Pickup, &[], ""),
    click("puts the sticks back", 10, 0, Pickup, &[], ""),
    click("shifts the stick out", 4, 0, QuickMove, &[], ""),
];

fn open(session: &mut Session, hand: &Sequence, label: &str) {
    session.step(
        label,
        &[hand.click(MAIN_HAND, CRAFTER, Direction::West, SIDE)],
        STEP,
    );
}

fn toggle(session: &mut Session, label: &str, slot: i32, enabled: bool) {
    let container = session.transcript.container;
    session.step(
        label,
        &[play::container_slot_state_changed(slot, container, enabled)],
        STEP,
    );
}

fn close(session: &mut Session, label: &str) {
    let container = session.transcript.container;
    session.step(label, &[play::container_close(container)], STEP);
}

fn crafting(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    session.transcript.scattered_drops = true;
    run(session, SETUP);
    let hand = Sequence::default();
    open(session, &hand, "opens the crafter");
    toggle(session, "disables the last slot", 8, false);
    toggle(session, "tries to disable a filled slot", 0, false);
    container_clicks(session, LOADING);
    toggle(session, "enables the last slot again", 8, true);
    toggle(session, "disables the last slot once more", 8, false);
    close(session, "closes the crafter");
    run(
        session,
        &[
            "setblock 2 -59 0 redstone_block",
            "setblock 2 -59 -2 redstone_block",
            "setblock 1 -60 3 redstone_block",
        ],
    );
    step_ticks(session, CRAFT_TICKS);
    run(
        session,
        &[
            "data get block 2 -60 0",
            "data get block 3 -60 0 Items",
            "data get block 2 -60 3",
            "data get block 2 -60 -2",
        ],
    );
    run(session, &["setblock 2 -59 0 air", "setblock 1 -60 3 air"]);
    step_ticks(session, CRAFT_TICKS);
    run(
        session,
        &[
            "setblock 2 -59 0 redstone_block",
            "setblock 1 -60 3 redstone_block",
        ],
    );
    step_ticks(session, CRAFT_TICKS);
    run(
        session,
        &[
            "data get block 2 -60 0",
            "data get block 3 -60 0 Items",
            "data get block 2 -60 3",
        ],
    );
    run(session, SMALLEST_STACKS);
    step_ticks(session, FEED_TICKS);
    run(
        session,
        &[
            "data get block 5 -60 6 Items",
            "data get block 5 -59 6 Items",
        ],
    );
}

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "crafter",
        &[(OPERATOR, crafting)],
    )
}
