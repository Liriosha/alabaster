use std::net::SocketAddr;

use super::commands::run;
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

pub const GROUP: &str = "block-experience";

const FIELD: &[&str] = &[
    "gamerule random_tick_speed 0",
    "tp @s 0.5 -60 0.5 0 0",
    "tick freeze",
];
const DESTROYED: &[&str] = &[
    "setblock 6 -60 2 minecraft:sculk",
    "setblock 6 -60 2 minecraft:air destroy",
    "execute if entity @e[type=experience_orb,x=6.5,y=-59.5,z=2.5,distance=..0.5]",
    "data get entity @e[type=experience_orb,x=6.5,y=-59.5,z=2.5,distance=..0.5,limit=1] Value",
    "setblock 6 -60 6 minecraft:sculk",
    "fill 6 -60 6 6 -60 6 minecraft:air destroy",
    "execute if entity @e[type=experience_orb,x=6.5,y=-59.5,z=6.5,distance=..0.5]",
    "setblock 6 -60 10 minecraft:sculk",
    "setblock 6 -60 10 minecraft:stone destroy",
    "execute if entity @e[type=experience_orb,x=6.5,y=-59.5,z=10.5,distance=..0.5]",
    "gamerule block_drops false",
    "setblock 6 -60 14 minecraft:sculk",
    "setblock 6 -60 14 minecraft:air destroy",
    "execute if entity @e[type=experience_orb,x=6.5,y=-59.5,z=14.5,distance=..0.5]",
    "gamerule block_drops true",
    "setblock 6 -60 10 minecraft:air",
    "kill @e[type=experience_orb]",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios((vanilla, None), (ours, None), GROUP, &[(OPERATOR, destroy)])
}

fn destroy(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    session.transcript.scattered_drops = true;
    run(session, FIELD);
    run(session, DESTROYED);
}
