use std::net::SocketAddr;

use super::commands::{run, step_ticks_on_sync, synced_command};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;
use super::waits::STEP;

const SETUP: &[&str] = &[
    "gamerule random_tick_speed 0",
    "tp @s 0.5 -60 -3.5 0 30",
    "tick freeze",
];
const POWERED: &[&str] = &[
    "setblock 2 -60 2 tnt",
    "setblock 3 -60 2 redstone_block",
    "setblock -2 -60 2 redstone_block",
    "setblock -2 -59 2 tnt[unstable=true]",
    "setblock 0 -60 2 tnt",
    "setblock 1 -60 2 lever[face=floor,powered=true]",
    "setblock 0 -60 4 tnt",
    "setblock 1 -60 4 redstone_torch",
];
const DISABLED: &[&str] = &[
    "gamerule tnt_explodes false",
    "setblock -4 -60 4 tnt",
    "setblock -3 -60 4 redstone_block",
    "setblock -4 -60 5 redstone_block",
    "execute if block -4 -60 4 tnt",
    "gamerule tnt_explodes true",
    "setblock -4 -60 3 stone",
    "execute if block -4 -60 4 tnt",
];
const DISPENSER: &[&str] = &[
    "kill @e[type=tnt]",
    r#"setblock 4 -60 6 dispenser[facing=up]{Items:[{Slot:0b,id:"minecraft:tnt",count:2}]}"#,
];
const CHECKS: &[&str] = &[
    "data get block 4 -60 6 Items",
    "execute if entity @e[type=tnt]",
    "kill @e[type=tnt]",
    "fill -4 -60 2 5 -58 6 air",
    "tick unfreeze",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "tnt-priming",
        &[(OPERATOR, prime)],
    )
}

fn prime(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    run(session, SETUP);
    run(session, POWERED);
    run(session, DISABLED);
    run(session, DISPENSER);
    let sync = synced_command(session, "setblock 5 -60 6 redstone_block", STEP);
    step_ticks_on_sync(session, sync + 1, 4);
    run(session, CHECKS);
}
