use std::net::SocketAddr;

use super::commands::{self, step_ticks_at_once};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scattered_scenarios;
use super::spawned::type_id;

const CATCH_TICKS: u64 = 1;
const TRANSFER_TICKS: u64 = 60;
const EMPTY_TICKS: u64 = 20;

const SETUP: &[&str] = &[
    "gamerule random_tick_speed 0",
    "tp @s 16.5 -60 8.5 180 0",
    "tick freeze",
];

const JUKEBOXES: &[&str] = &[
    "setblock 2 -60 0 minecraft:jukebox",
    "setblock 3 -60 0 minecraft:comparator[facing=west]",
    r#"setblock 2 -59 0 minecraft:hopper[facing=down]{Items:[{Slot:0b,id:"minecraft:stick",count:1},{Slot:1b,id:"minecraft:music_disc_cat",count:1}]}"#,
    r#"setblock 5 -60 0 minecraft:jukebox[has_record=true]{RecordItem:{id:"minecraft:music_disc_13",count:1}}"#,
    "setblock 5 -61 0 minecraft:hopper[facing=down]",
    r#"setblock 8 -60 0 minecraft:jukebox[has_record=true]{RecordItem:{id:"minecraft:music_disc_13",count:1}}"#,
    r#"setblock 8 -61 0 minecraft:hopper[facing=down]{Items:[{Slot:0b,id:"minecraft:dirt",count:1},{Slot:1b,id:"minecraft:dirt",count:1},{Slot:2b,id:"minecraft:dirt",count:1},{Slot:3b,id:"minecraft:dirt",count:1},{Slot:4b,id:"minecraft:dirt",count:1}]}"#,
];

const CATCHING: &[&str] = &[
    "setblock 33 -60 0 minecraft:jukebox",
    "setblock 33 -59 0 minecraft:hopper[facing=down]",
    r#"summon minecraft:item 33.5 -57.5 0.5 {Item:{id:"minecraft:music_disc_blocks",count:1}}"#,
];

const BOOKSHELVES: &[&str] = &[
    "setblock 11 -60 0 minecraft:chiseled_bookshelf[facing=south]",
    "setblock 10 -60 0 minecraft:comparator[facing=east]",
    r#"setblock 12 -60 0 minecraft:hopper[facing=west]{Items:[{Slot:0b,id:"minecraft:book",count:2},{Slot:1b,id:"minecraft:stick",count:1},{Slot:2b,id:"minecraft:enchanted_book",count:1},{Slot:3b,id:"minecraft:writable_book",count:1}]}"#,
    r#"setblock 15 -60 0 minecraft:chiseled_bookshelf[facing=south,slot_0_occupied=true,slot_2_occupied=true]{Items:[{Slot:0b,id:"minecraft:book",count:1},{Slot:2b,id:"minecraft:enchanted_book",count:1}]}"#,
    "setblock 15 -61 0 minecraft:hopper[facing=down]",
    r#"setblock 18 -60 0 minecraft:chiseled_bookshelf[facing=south,slot_0_occupied=true]{Items:[{Slot:0b,id:"minecraft:book",count:1}]}"#,
    r#"setblock 18 -61 0 minecraft:hopper[facing=down]{Items:[{Slot:0b,id:"minecraft:book",count:64},{Slot:1b,id:"minecraft:book",count:64},{Slot:2b,id:"minecraft:book",count:64},{Slot:3b,id:"minecraft:book",count:64},{Slot:4b,id:"minecraft:stick",count:1}]}"#,
];

const POTS_AND_SHELVES: &[&str] = &[
    "setblock 21 -60 0 minecraft:decorated_pot",
    r#"setblock 21 -59 0 minecraft:hopper[facing=down]{Items:[{Slot:0b,id:"minecraft:cobblestone",count:3},{Slot:1b,id:"minecraft:dirt",count:1}]}"#,
    r#"setblock 24 -60 0 minecraft:decorated_pot{item:{id:"minecraft:apple",count:2}}"#,
    "setblock 24 -61 0 minecraft:hopper[facing=down]",
    "setblock 27 -60 0 minecraft:shelf[facing=south]",
    "setblock 27 -60 1 minecraft:comparator[facing=north]",
    r#"setblock 27 -59 0 minecraft:hopper[facing=down]{Items:[{Slot:0b,id:"minecraft:apple",count:2}]}"#,
    r#"setblock 30 -60 0 minecraft:shelf[facing=south]{Items:[{Slot:1b,id:"minecraft:stick",count:3}]}"#,
    "setblock 30 -61 0 minecraft:hopper[facing=down]",
];

const EMPTYING: &[&str] = &[
    "setblock 2 -61 0 minecraft:rail[shape=east_west]",
    r#"summon minecraft:hopper_minecart 2.5 -61 0.5 {Tags:["first_puller"]}"#,
    "setblock 33 -61 0 minecraft:rail[shape=east_west]",
    r#"summon minecraft:hopper_minecart 33.5 -61 0.5 {Tags:["second_puller"]}"#,
];

const READ: &[&str] = &[
    "data get block 2 -60 0",
    "data get block 2 -59 0 Items",
    r#"tellraw @s {"nbt":"Items","entity":"@e[tag=first_puller,limit=1]"}"#,
    "data get block 3 -60 0 OutputSignal",
    "data get block 5 -60 0",
    "data get block 5 -61 0 Items",
    "data get block 8 -60 0",
    "data get block 8 -61 0 Items",
    "data get block 33 -60 0",
    "data get block 33 -59 0 Items",
    r#"tellraw @s {"nbt":"Items","entity":"@e[tag=second_puller,limit=1]"}"#,
    "data get block 11 -60 0",
    "data get block 12 -60 0 Items",
    "data get block 10 -60 0 OutputSignal",
    "data get block 15 -60 0",
    "data get block 15 -61 0 Items",
    "data get block 18 -60 0",
    "data get block 18 -61 0 Items",
    "data get block 21 -60 0",
    "data get block 21 -59 0 Items",
    "data get block 24 -60 0",
    "data get block 24 -61 0 Items",
    "data get block 27 -60 0",
    "data get block 27 -59 0 Items",
    "data get block 27 -60 1 OutputSignal",
    "data get block 30 -60 0",
    "data get block 30 -61 0 Items",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scattered_scenarios(
        (vanilla, None),
        (ours, None),
        "hopper-blocks",
        &[(OPERATOR, hoppers)],
    )
}

fn hoppers(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    session.transcript.scattered_drops = true;
    session
        .transcript
        .hidden_mover_kinds
        .push(type_id("minecraft:hopper_minecart"));
    commands::run(session, SETUP);
    commands::run(session, CATCHING);
    step_ticks_at_once(session, CATCH_TICKS);
    commands::run(session, JUKEBOXES);
    commands::run(session, BOOKSHELVES);
    commands::run(session, POTS_AND_SHELVES);
    step_ticks_at_once(session, TRANSFER_TICKS);
    commands::run(session, EMPTYING);
    step_ticks_at_once(session, EMPTY_TICKS);
    commands::run(session, READ);
    commands::run(
        session,
        &[
            "kill @e[type=hopper_minecart]",
            "kill @e[type=item]",
            "tick unfreeze",
        ],
    );
}
