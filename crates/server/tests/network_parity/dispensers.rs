use std::net::SocketAddr;

use calcite_data::packets::play::clientbound as play_out;
use calcite_protocol::play;

use super::commands::{resave_chunks, run, wait_out_chunk_saves};
use super::join::Session;
use super::normalize::hex;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;
use super::waits::STEP;

const RESAVED: &[&str] = &["76 -58 20", "14 -58 1", "14 -58 -14", "-14 -58 -14"];
const SETUP: &[&str] = &[
    "gamerule random_tick_speed 0",
    "setblock 4 -60 4 dispenser[facing=up]{Items:[{Slot:8b,id:\"minecraft:apple\",count:1}]}",
    "tp @s 4.5 -59 4.5 0 60",
    "setblock 68 -60 30 chest",
    "setblock 67 -60 30 dropper[facing=east]{Items:[{Slot:0b,id:\"minecraft:dirt\",count:2}]}",
    "setblock 72 -60 30 dispenser[facing=down]",
];

const FIRING: &[(&str, bool)] = &[
    ("setblock 5 -60 4 redstone_block", true),
    ("setblock 5 -60 4 air", false),
    (
        "setblock 4 -60 4 dropper[facing=up]{Items:[{Slot:3b,id:\"minecraft:stone\",count:2}]}",
        false,
    ),
    ("setblock 5 -60 4 redstone_block", true),
    ("setblock 67 -59 30 redstone_block", false),
    ("setblock 72 -59 30 redstone_block", false),
];

const BEHAVIORS: &[&str] = &[
    "setblock 6 -61 8 air",
    "setblock 6 -60 8 dispenser[facing=down]{Items:[{Slot:0b,id:\"minecraft:water_bucket\",count:1}]}",
    "setblock 7 -60 8 redstone_block",
    "setblock 7 -60 8 air",
    "setblock 7 -60 8 redstone_block",
    "setblock 7 -60 8 air",
    "setblock 7 -60 8 redstone_block",
    "setblock 7 -60 8 air",
    "setblock 6 -60 8 dispenser[facing=down]{Items:[{Slot:0b,id:\"minecraft:glass_bottle\",count:2}]}",
    "setblock 7 -60 8 redstone_block",
    "setblock 7 -60 8 air",
    "setblock 2 -60 8 beehive[facing=west,honey_level=5]",
    "setblock 3 -60 8 dispenser[facing=west]{Items:[{Slot:0b,id:\"minecraft:glass_bottle\",count:1}]}",
    "setblock 3 -60 9 redstone_block",
    "setblock 3 -60 9 air",
    "setblock 3 -60 9 redstone_block",
    "setblock 3 -60 9 air",
    "setblock 2 -60 11 beehive[facing=west,honey_level=5]",
    "setblock 3 -60 11 dispenser[facing=west]{Items:[{Slot:0b,id:\"minecraft:shears\",count:1}]}",
    "setblock 3 -60 12 redstone_block",
    "setblock 2 -60 14 respawn_anchor[charges=3]",
    "setblock 3 -60 14 dispenser[facing=west]{Items:[{Slot:0b,id:\"minecraft:glowstone\",count:3}]}",
    "setblock 3 -60 15 redstone_block",
    "setblock 3 -60 15 air",
    "setblock 3 -60 15 redstone_block",
    "setblock 3 -60 15 air",
    "setblock 3 -60 15 redstone_block",
];

const REGISTRY: &[(&str, bool)] = &[
    ("gamerule tnt_explodes false", false),
    (
        "setblock 9 -60 -3 dispenser[facing=east]{Items:[{Slot:0b,id:\"minecraft:tnt\",count:1}]}",
        false,
    ),
    ("setblock 8 -60 -3 redstone_block", true),
    ("setblock 10 -60 0 tnt", false),
    (
        "setblock 9 -60 0 dispenser[facing=east]{Items:[{Slot:0b,id:\"minecraft:flint_and_steel\",count:1}]}",
        false,
    ),
    ("setblock 8 -60 0 redstone_block", true),
    (
        "setblock 9 -60 3 dispenser[facing=east]{Items:[{Slot:0b,id:\"minecraft:flint_and_steel\",count:1}]}",
        false,
    ),
    ("setblock 8 -60 3 redstone_block", true),
    ("setblock 10 -60 3 air", false),
    ("setblock 10 -60 6 candle", false),
    (
        "setblock 9 -60 6 dispenser[facing=east]{Items:[{Slot:0b,id:\"minecraft:flint_and_steel\",count:1}]}",
        false,
    ),
    ("setblock 8 -60 6 redstone_block", true),
    ("setblock 10 -60 9 stone", false),
    (
        "setblock 9 -60 9 dispenser[facing=east]{Items:[{Slot:0b,id:\"minecraft:flint_and_steel\",count:1}]}",
        false,
    ),
    ("setblock 8 -60 9 redstone_block", true),
    ("setblock 10 -60 12 copper_block", false),
    (
        "setblock 9 -60 12 dispenser[facing=east]{Items:[{Slot:0b,id:\"minecraft:honeycomb\",count:2}]}",
        false,
    ),
    ("setblock 8 -60 12 redstone_block", true),
    ("setblock 8 -60 12 air", false),
    ("setblock 8 -60 12 redstone_block", true),
    ("setblock -1 -60 -3 dirt", false),
    (
        "setblock 0 -60 -3 dispenser[facing=west]{Items:[{Slot:0b,id:\"minecraft:potion\",count:1,components:{\"minecraft:potion_contents\":{potion:\"minecraft:water\"}}}]}",
        false,
    ),
    ("setblock 1 -60 -3 redstone_block", true),
    ("setblock 1 -60 -3 air", false),
    (
        "setblock 0 -60 -3 dispenser[facing=west]{Items:[{Slot:0b,id:\"minecraft:potion\",count:1,components:{\"minecraft:potion_contents\":{potion:\"minecraft:awkward\"}}}]}",
        false,
    ),
    ("setblock 1 -60 -3 redstone_block", true),
    (
        "setblock 0 -60 0 dispenser[facing=west]{Items:[{Slot:0b,id:\"minecraft:powder_snow_bucket\",count:1}]}",
        false,
    ),
    ("setblock 1 -60 0 redstone_block", true),
    ("summon sheep -0.5 -60 3.5 {NoAI:1b}", false),
    (
        "setblock 0 -60 3 dispenser[facing=west]{Items:[{Slot:0b,id:\"minecraft:shears\",count:1}]}",
        false,
    ),
    ("setblock 1 -60 3 redstone_block", true),
    ("setblock 1 -60 3 air", false),
    ("setblock 1 -60 3 redstone_block", true),
    ("summon cow -0.5 -60 6.5 {NoAI:1b}", false),
    (
        "setblock 0 -60 6 dispenser[facing=west]{Items:[{Slot:0b,id:\"minecraft:diamond_chestplate\",count:1}]}",
        false,
    ),
    ("setblock 1 -60 6 redstone_block", true),
    (
        "setblock 12 -60 -3 dispenser[facing=down]{Items:[{Slot:0b,id:\"minecraft:snowball\",count:2}]}",
        false,
    ),
    ("setblock 12 -60 -4 redstone_block", true),
    ("setblock 14 -61 6 farmland", false),
    ("setblock 14 -60 6 torchflower_crop", false),
    (
        "setblock 14 -59 6 dispenser[facing=down]{Items:[{Slot:0b,id:\"minecraft:bone_meal\",count:3}]}",
        false,
    ),
    ("setblock 15 -59 6 redstone_block", true),
    ("setblock 15 -59 6 air", false),
    ("setblock 14 -60 6 stone", false),
    ("setblock 15 -59 6 redstone_block", true),
    ("setblock 20 -60 6 netherrack", false),
    ("setblock 21 -60 6 crimson_nylium", false),
    (
        "setblock 19 -60 6 dispenser[facing=east]{Items:[{Slot:0b,id:\"minecraft:bone_meal\",count:2}]}",
        false,
    ),
    ("setblock 18 -60 6 redstone_block", true),
    ("setblock 20 -60 9 grass_block", false),
    ("setblock 20 -59 9 stone", false),
    (
        "setblock 19 -60 9 dispenser[facing=east]{Items:[{Slot:0b,id:\"minecraft:bone_meal\",count:1}]}",
        false,
    ),
    ("setblock 18 -60 9 redstone_block", true),
    (
        "setblock 16 -60 -3 dispenser[facing=east]{Items:[{Slot:0b,id:\"minecraft:red_shulker_box\",count:2,components:{\"minecraft:custom_name\":\"Box\",\"minecraft:container\":[{slot:0,item:{id:\"minecraft:stone\",count:3}}]}}]}",
        false,
    ),
    ("setblock 15 -60 -3 redstone_block", true),
    ("setblock 15 -60 -3 air", false),
    ("setblock 15 -60 -3 redstone_block", true),
    (
        "setblock 16 -60 -7 dispenser[facing=east]{Items:[{Slot:0b,id:\"minecraft:blue_shulker_box\",count:1,components:{\"minecraft:block_state\":{facing:\"down\",bogus:\"x\"},\"minecraft:container\":[{slot:4,item:{id:\"minecraft:dirt\",count:5}}]}}]}",
        false,
    ),
    ("setblock 15 -60 -7 redstone_block", true),
    ("data get block 17 -60 -7", false),
    ("summon pig -0.5 -60 9.5 {NoAI:1b}", false),
    (
        "setblock 0 -60 9 dispenser[facing=west]{Items:[{Slot:0b,id:\"minecraft:saddle\",count:1}]}",
        false,
    ),
    ("setblock 1 -60 9 redstone_block", true),
    ("setblock 5 -60 4 air", false),
    (
        "setblock 4 -60 4 dispenser[facing=up]{Items:[{Slot:0b,id:\"minecraft:iron_helmet\",count:2}]}",
        false,
    ),
    ("setblock 5 -60 4 redstone_block", true),
    ("setblock 5 -60 4 air", false),
    ("setblock 5 -60 4 redstone_block", true),
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "dispensers",
        &[(OPERATOR, fire)],
    )
}

fn fire(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    session.transcript.scattered_drops = true;
    run(session, SETUP);
    wait_out_chunk_saves(session);
    fire_all(session, FIRING);
    run(session, BEHAVIORS);
    fire_all(session, REGISTRY);
    resave_chunks(session, RESAVED);
}

pub(super) fn fire_all(session: &mut Session, commands: &[(&str, bool)]) {
    for &(command, fires) in commands {
        if fires {
            session.awaiting(
                &format!("/{command}"),
                &[play::chat_command(command)],
                dispenses,
                STEP,
            );
        } else {
            run(session, &[command]);
        }
    }
}

fn dispenses(entry: &str) -> bool {
    entry.starts_with(&hex(&[play_out::LEVEL_EVENT as u8]))
}
