use std::net::SocketAddr;

use super::commands::{resave_chunks, run, step_ticks_at_once};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

pub const GROUP: &str = "sniffer-eggs";

const FIELD: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule block_drops false",
    "tp @s 0.5 -60 0.5 0 0",
    "tick freeze",
];
const NEAR: &[&str] = &[
    "setblock 2 -61 3 minecraft:moss_block",
    "setblock 2 -60 3 minecraft:sniffer_egg",
    "setblock 4 -60 3 minecraft:sniffer_egg[hatch=1]",
    "execute if block 2 -60 3 minecraft:sniffer_egg[hatch=0]",
    "setblock 2 -60 3 minecraft:air",
    "setblock 4 -60 3 minecraft:air",
];
const FAR: &[&str] = &[
    "forceload add 384 -16 431 31",
    "fill 402 -60 2 410 -59 6 minecraft:glass",
    "fill 403 -60 3 405 -59 5 minecraft:air",
    "fill 407 -60 3 409 -59 5 minecraft:air",
    "setblock 404 -61 4 minecraft:moss_block",
    "setblock 404 -60 4 minecraft:sniffer_egg",
    "setblock 408 -60 4 minecraft:sniffer_egg",
    "tick rate 10000",
];
const STAGE_TICKS: [u64; 10] = [3990, 320, 3680, 620, 3380, 920, 3080, 620, 7380, 920];
const STAGES: [&[&str]; 10] = [
    &[
        "execute if block 404 -60 4 minecraft:sniffer_egg[hatch=0]",
        "execute if block 408 -60 4 minecraft:sniffer_egg[hatch=0]",
    ],
    &[
        "execute if block 404 -60 4 minecraft:sniffer_egg[hatch=1]",
        "execute if block 408 -60 4 minecraft:sniffer_egg[hatch=0]",
    ],
    &[
        "execute if block 404 -60 4 minecraft:sniffer_egg[hatch=1]",
        "execute if block 408 -60 4 minecraft:sniffer_egg[hatch=0]",
    ],
    &[
        "execute if block 404 -60 4 minecraft:sniffer_egg[hatch=2]",
        "execute if block 408 -60 4 minecraft:sniffer_egg[hatch=1]",
    ],
    &[
        "execute if block 404 -60 4 minecraft:sniffer_egg[hatch=2]",
        "execute if entity @e[type=sniffer]",
    ],
    &[
        "execute if block 404 -60 4 minecraft:air",
        "execute if block 408 -60 4 minecraft:sniffer_egg[hatch=1]",
        "execute if entity @e[type=sniffer,x=403,y=-61,z=3,dx=3,dy=3,dz=3]",
        "data get entity @e[type=sniffer,limit=1] Age 0.0001",
        "data get entity @e[type=sniffer,limit=1] PersistenceRequired",
        "data get entity @e[type=sniffer,limit=1] Health",
        "kill @e[type=sniffer]",
    ],
    &["execute if block 408 -60 4 minecraft:sniffer_egg[hatch=1]"],
    &["execute if block 408 -60 4 minecraft:sniffer_egg[hatch=2]"],
    &[
        "execute if block 408 -60 4 minecraft:sniffer_egg[hatch=2]",
        "execute if entity @e[type=sniffer]",
    ],
    &[
        "execute if block 408 -60 4 minecraft:air",
        "execute if entity @e[type=sniffer,x=407,y=-61,z=3,dx=3,dy=3,dz=3]",
        "data get entity @e[type=sniffer,limit=1] Age 0.0001",
        "kill @e[type=sniffer]",
    ],
];
const DYING_TICKS: u64 = 25;
const CLEARED: &[&str] = &["tick rate 20"];
const RESAVED: &[&str] = &["6 -60 6", "410 -60 10"];
const UNLOADED: &[&str] = &["forceload remove 384 -16 431 31"];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios((vanilla, None), (ours, None), GROUP, &[(OPERATOR, hatch)])
}

fn hatch(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    run(session, FIELD);
    run(session, NEAR);
    run(session, FAR);
    for (ticks, checks) in STAGE_TICKS.into_iter().zip(STAGES) {
        step_ticks_at_once(session, ticks);
        run(session, checks);
    }
    step_ticks_at_once(session, DYING_TICKS);
    run(session, CLEARED);
    resave_chunks(session, RESAVED);
    run(session, UNLOADED);
}
