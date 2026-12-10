use std::net::SocketAddr;

use super::commands::{run, step_ticks_at_once};
use super::interaction::Sequence;
use super::join::Session;
use super::placement::{CLEAR, RESTORE, SETUP, ground, place};
use super::players::OPERATOR;
use super::scenario::compare_scenarios;
use super::spawned::type_id;

const ITEM: &str = "minecraft:item";

const BUILD: &[&str] = &[
    "tick freeze",
    "setblock -1 -61 3 dirt_path",
    "setblock -3 -61 3 farmland",
    r#"summon armor_stand -0.5 -60.0625 3.5 {NoGravity:1b,UUID:[I;8,8,8,8],Tags:["path"]}"#,
    r#"summon armor_stand -2.5 -60.0625 3.5 {NoGravity:1b,UUID:[I;9,9,9,9],Tags:["farmland"]}"#,
];
const COVER: &[&str] = &["setblock -1 -60 3 stone", "setblock -3 -60 3 stone"];
const CHECKS: &[&str] = &[
    r#"tellraw @s {"nbt":"Pos","entity":"@e[tag=path,limit=1]"}"#,
    r#"tellraw @s {"nbt":"Pos","entity":"@e[tag=farmland,limit=1]"}"#,
];
const CLEAN: &[&str] = &[
    "kill @e[type=armor_stand]",
    "kill @e[type=item]",
    CLEAR,
    "fill -4 -61 1 4 -61 6 grass_block",
    "tick unfreeze",
    RESTORE,
];

const WALL: &[&str] = &[
    "tick freeze",
    "setblock 2 -60 4 cobblestone_wall",
    "setblock 0 -59 4 piston[facing=east]",
    "setblock 1 -59 4 stone",
    "setblock -1 -59 4 redstone_block",
];
const WALL_NEIGHBOURS: &[&str] = &[
    "setblock 3 -60 4 cobblestone_wall",
    "setblock 2 -60 5 stone",
    "setblock 2 -60 5 air",
];

const RIDER: &[&str] = &[
    "tick freeze",
    "setblock 1 -59 3 stone",
    r#"summon item 1.5 -59.2 3.5 {Item:{id:"minecraft:stone",count:1},NoGravity:1b,Age:-32768,PickupDelay:32767,Tags:["carrier"],Passengers:[{id:"minecraft:item",Item:{id:"minecraft:dirt",count:1},NoGravity:1b,Age:-32768,PickupDelay:32767,Tags:["rider"]}]}"#,
];
const RIDER_CHECKS: &[&str] = &[
    r#"tellraw @s {"nbt":"Pos","entity":"@e[tag=carrier,limit=1]"}"#,
    r#"tellraw @s {"nbt":"Pos","entity":"@e[tag=rider,limit=1]"}"#,
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "pushing-up",
        &[(OPERATOR, push_up)],
    )
}

fn push_up(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    run(session, SETUP);
    run(session, BUILD);
    run(session, COVER);
    step_ticks_at_once(session, 2);
    run(session, CHECKS);
    run(session, CLEAN);
    run(session, WALL);
    step_ticks_at_once(session, 2);
    run(session, WALL_NEIGHBOURS);
    step_ticks_at_once(session, 2);
    run(session, CLEAN);
    session.transcript.hidden_mover_kinds.push(type_id(ITEM));
    run(session, RIDER);
    run(session, RIDER_CHECKS);
    place(session, &Sequence::default(), "dirt_path", ground(1, 3));
    run(session, RIDER_CHECKS);
    run(session, CLEAN);
}
