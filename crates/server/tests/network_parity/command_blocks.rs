use std::net::SocketAddr;

use super::commands::{run, step_ticks_at_once};
use super::join::Session;
use super::placement::{CLEAR, RESTORE, SETUP};
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

pub const CONSOLE: &[&str] = &["gamerule random_tick_speed 0"];
const PREPARE: &[&str] = &["scoreboard objectives add runs dummy", "tick freeze"];
const CHAIN: &[&str] = &[
    r#"setblock 0 -60 2 command_block[facing=east]{Command:"say hello"}"#,
    r#"setblock 1 -60 2 chain_command_block[facing=east]{Command:"scoreboard players add #chain runs 1",auto:1b}"#,
    r#"setblock 2 -60 2 chain_command_block[facing=east,conditional=true]{Command:"kill @e[type=pig]",auto:1b}"#,
    r#"setblock 3 -60 2 chain_command_block[facing=east,conditional=true]{Command:"say never",auto:1b}"#,
    r#"setblock 4 -60 2 chain_command_block[facing=up]{Command:"/setblock ~ ~1 ~ stone",auto:1b}"#,
    "setblock 0 -60 1 redstone_block",
];
const CHAIN_CHECKS: &[&str] = &[
    "data get block 0 -60 2 SuccessCount",
    "data get block 1 -60 2 SuccessCount",
    "data get block 2 -60 2 SuccessCount",
    "data get block 3 -60 2 SuccessCount",
    "data get block 4 -60 2 SuccessCount",
    "execute if data block 0 -60 2 LastOutput",
    "execute if data block 1 -60 2 LastOutput",
    "execute if data block 2 -60 2 LastOutput",
    "scoreboard players get #chain runs",
];
const SELF_REPLACING: &str =
    r#"setblock 6 -60 8 command_block{Command:"setblock ~ ~ ~ chain_command_block",auto:1b}"#;
const REPLACED_CHECKS: &[&str] = &[
    "data get block 6 -60 8 SuccessCount",
    "execute if data block 6 -60 8 LastOutput",
    "setblock 6 -60 8 air",
];
const REPEATING: &[&str] = &[
    r#"setblock -2 -60 4 repeating_command_block[facing=east]{Command:"scoreboard players add #reps runs 1",auto:1b}"#,
    "setblock -1 -60 4 comparator[facing=west]",
    "setblock 0 -60 4 redstone_lamp",
];
const STOP_REPEATING: &[&str] = &[
    "data merge block -2 -60 4 {auto:0b}",
    "scoreboard players get #reps runs",
];
const RING: &[&str] = &[
    r#"setblock 0 -60 6 command_block[facing=east]{Command:"scoreboard players add #ring runs 1"}"#,
    r#"setblock 1 -60 6 chain_command_block[facing=north]{Command:"scoreboard players add #ring runs 1",auto:1b}"#,
    r#"setblock 1 -60 5 chain_command_block[facing=east]{Command:"scoreboard players add #ring runs 1",auto:1b}"#,
    r#"setblock 2 -60 5 chain_command_block[facing=south]{Command:"scoreboard players add #ring runs 1",auto:1b}"#,
    r#"setblock 2 -60 6 chain_command_block[facing=west]{Command:"scoreboard players add #ring runs 1",auto:1b}"#,
    "setblock 0 -60 7 redstone_block",
];
const SHORT_CHAIN: &[&str] = &[
    "gamerule max_command_sequence_length 2",
    r#"setblock -4 -60 2 command_block[facing=south]{Command:"Searge"}"#,
    r#"setblock -4 -60 3 chain_command_block[facing=south]{Command:"scoreboard players add #short runs 1",auto:1b,TrackOutput:0b}"#,
    r#"setblock -4 -60 4 chain_command_block[facing=south]{Command:"scoreboard players add #short runs 1",auto:1b}"#,
    r#"setblock -4 -60 5 chain_command_block[facing=south]{Command:"scoreboard players add #short runs 1",auto:1b}"#,
    r#"setblock -3 -60 2 command_block{Command:"say named",CustomName:"Bob"}"#,
    "setblock -4 -60 1 redstone_block",
    "setblock -3 -60 1 redstone_block",
];
const SHORT_CHECKS: &[&str] = &[
    "data get block -4 -60 2 SuccessCount",
    "execute if data block -4 -60 3 LastOutput",
    "scoreboard players get #short runs",
    "gamerule max_command_sequence_length 65536",
    "gamerule command_blocks_work false",
    r#"setblock 3 -60 3 command_block{Command:"scoreboard players add #off runs 1"}"#,
    "setblock 3 -60 4 redstone_block",
];
const OFF_CHECKS: &[&str] = &[
    "data get block 3 -60 3 SuccessCount",
    "scoreboard players get #off runs",
    "gamerule command_blocks_work true",
    CLEAR,
    "setblock 0 -60 7 air",
];
const CARTS: &[&str] = &[
    "setblock -2 -61 3 redstone_block",
    "setblock -2 -60 3 activator_rail[shape=east_west]",
    "setblock 2 -61 3 redstone_block",
    "setblock 2 -60 3 activator_rail[shape=east_west]",
    r#"summon command_block_minecart -1.5 -60 3.5 {Tags:["counter"],UUID:[I;4,4,4,4],Command:"scoreboard players add #cart runs 1",TrackOutput:0b}"#,
    r#"summon command_block_minecart 2.5 -60 3.5 {Tags:["talker"],UUID:[I;5,5,5,5],Command:"say from the cart"}"#,
];
const CART_CHECKS: &[&str] = &[
    "scoreboard players get #cart runs",
    r#"tellraw @s {"nbt":"SuccessCount","entity":"@e[tag=counter,limit=1]"}"#,
    r#"tellraw @s {"nbt":"Command","entity":"@e[tag=talker,limit=1]"}"#,
    "kill @e[type=command_block_minecart]",
    "kill @e[type=item]",
    "tick unfreeze",
    "scoreboard objectives remove runs",
    CLEAR,
    RESTORE,
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "command-blocks",
        &[(OPERATOR, run_command_blocks)],
    )
}

fn run_command_blocks(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    run(session, SETUP);
    run(session, PREPARE);
    run(session, CHAIN);
    step_ticks_at_once(session, 1);
    run(session, CHAIN_CHECKS);
    run(session, &[SELF_REPLACING]);
    step_ticks_at_once(session, 1);
    run(session, REPLACED_CHECKS);
    run(session, REPEATING);
    step_ticks_at_once(session, 4);
    run(session, STOP_REPEATING);
    step_ticks_at_once(session, 4);
    run(session, &["scoreboard players get #reps runs"]);
    run(session, RING);
    step_ticks_at_once(session, 1);
    run(session, &["scoreboard players get #ring runs"]);
    run(session, SHORT_CHAIN);
    step_ticks_at_once(session, 1);
    run(session, SHORT_CHECKS);
    step_ticks_at_once(session, 1);
    run(session, OFF_CHECKS);
    run(session, CARTS);
    step_ticks_at_once(session, 9);
    run(session, CART_CHECKS);
}
