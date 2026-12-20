use std::net::SocketAddr;

use super::commands::{self, step_ticks_at_once};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scattered_scenarios;
use super::spawned::type_id;

const MOVERS: [&str; 3] = [
    "minecraft:chest_minecart",
    "minecraft:hopper_minecart",
    "minecraft:oak_chest_boat",
];
const TRANSFER_TICKS: u64 = 30;
const DROP_TICKS: u64 = 6;

const SETUP: &[&str] = &[
    "gamerule random_tick_speed 0",
    "tp @s 10.5 -60 6.5 180 0",
    "tick freeze",
];

const FILLED: &[&str] = &[
    "setblock 2 -60 0 minecraft:rail[shape=east_west]",
    r#"summon minecraft:chest_minecart 2.5 -60 0.5 {Tags:["filled"]}"#,
    r#"setblock 2 -59 0 minecraft:hopper[facing=down]{Items:[{Slot:0b,id:"minecraft:apple",count:3}]}"#,
    "setblock 5 -61 0 minecraft:hopper[facing=down]",
    "setblock 5 -60 0 minecraft:rail[shape=east_west]",
    r#"summon minecraft:chest_minecart 5.5 -60 0.5 {Tags:["emptied"],Items:[{Slot:3b,id:"minecraft:bread",count:2}]}"#,
    "setblock 8 -60 0 minecraft:rail[shape=east_west]",
    r#"setblock 8 -59 0 minecraft:chest{Items:[{Slot:1b,id:"minecraft:carrot",count:2}]}"#,
    r#"summon minecraft:hopper_minecart 8.5 -60 0.5 {Tags:["under_chest"]}"#,
    "setblock 11 -60 0 minecraft:rail[shape=east_west]",
    "setblock 11 -59 0 minecraft:chest",
    r#"summon minecraft:hopper_minecart 11.5 -60 0.5 {Tags:["under_empty"]}"#,
    r#"summon minecraft:item 11.5 -60 0.5 {Item:{id:"minecraft:stick",count:4}}"#,
    r#"summon minecraft:oak_chest_boat 17.5 -60 0.5 {Tags:["boat"]}"#,
    r#"setblock 17 -59 0 minecraft:hopper[facing=down]{Items:[{Slot:0b,id:"minecraft:egg",count:1}]}"#,
    "setblock 20 -61 0 minecraft:hopper[facing=down]",
    "setblock 20 -60 0 minecraft:rail[shape=east_west]",
    r#"summon minecraft:chest_minecart 20.5 -60 0.5 {Tags:["looted"],LootTable:"minecraft:chests/simple_dungeon",LootTableSeed:7L}"#,
];

const DROPPING: &[&str] = &[
    "setblock 14 -60 0 minecraft:rail[shape=east_west]",
    r#"summon minecraft:chest_minecart 14.5 -60 0.5 {Tags:["dropped_into"]}"#,
    r#"setblock 13 -60 0 minecraft:dropper[facing=east]{Items:[{Slot:4b,id:"minecraft:flint",count:2}]}"#,
    "setblock 13 -59 0 minecraft:redstone_block",
];

const READ: &[&str] = &[
    r#"tellraw @s {"nbt":"Items","entity":"@e[tag=filled,limit=1]"}"#,
    "data get block 2 -59 0 Items",
    r#"tellraw @s {"nbt":"Items","entity":"@e[tag=emptied,limit=1]"}"#,
    "data get block 5 -61 0 Items",
    r#"tellraw @s {"nbt":"Items","entity":"@e[tag=under_chest,limit=1]"}"#,
    "data get block 8 -59 0 Items",
    r#"tellraw @s {"nbt":"Items","entity":"@e[tag=under_empty,limit=1]"}"#,
    r#"tellraw @s {"nbt":"Items","entity":"@e[tag=boat,limit=1]"}"#,
    "data get block 17 -59 0 Items",
    r#"tellraw @s {"nbt":"Items","entity":"@e[tag=looted,limit=1]"}"#,
    r#"tellraw @s {"nbt":"LootTable","entity":"@e[tag=looted,limit=1]"}"#,
    "data get block 20 -61 0 Items",
    r#"tellraw @s {"nbt":"Items","entity":"@e[tag=dropped_into,limit=1]"}"#,
    "data get block 13 -60 0 Items",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scattered_scenarios(
        (vanilla, None),
        (ours, None),
        "cart-hoppers",
        &[(OPERATOR, hoppers)],
    )
}

fn hoppers(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    session.transcript.scattered_drops = true;
    for kind in MOVERS {
        session.transcript.hidden_mover_kinds.push(type_id(kind));
    }
    commands::run(session, SETUP);
    commands::run(session, FILLED);
    step_ticks_at_once(session, TRANSFER_TICKS);
    commands::run(session, DROPPING);
    step_ticks_at_once(session, DROP_TICKS);
    commands::run(session, READ);
    commands::run(
        session,
        &[
            "kill @e[type=!player]",
            "kill @e[type=item]",
            "tick unfreeze",
        ],
    );
}
