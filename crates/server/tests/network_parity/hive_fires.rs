use std::net::SocketAddr;

use super::commands::{run, step_ticks_at_once};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

pub const GROUP: &str = "hive-fires";

const BLAST_TICKS: u64 = 8;
const BEE: &str =
    "{entity_data:{id:\"minecraft:bee\",NoAI:1b,Silent:1b},ticks_in_hive:0,min_ticks_in_hive:2400}";

const FIELD: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule block_drops false",
    "difficulty easy",
    "tp @s 0.5 -60 0.5 0 0",
    "tick freeze",
    "fill 20 -57 -23 26 -57 -17 minecraft:obsidian",
    "summon tnt 22.5 -56 -19.5 {fuse:5s}",
];
const BLASTED: [i32; 3] = [23, -55, -20];
const BLAST_CHECKS: &[&str] = &[
    "execute if block 23 -55 -20 minecraft:air",
    "execute if entity @e[type=bee,x=20,y=-57,z=-23,dx=7,dy=6,dz=7]",
    "kill @e[type=bee]",
    "gamerule block_drops true",
];
const PLACED_BESIDE: [i32; 3] = [6, -60, 7];
const BESIDE_FIRE: &[&str] = &["setblock 6 -60 8 minecraft:fire strict"];
const BESIDE_CHECKS: &[&str] = &[
    "data get block 6 -60 7 bees",
    "execute if entity @e[type=bee,x=5,y=-61,z=6,dx=3,dy=3,dz=3]",
];
const MERGE_CHECKS: &[&str] = &[
    "data get block 6 -60 7 bees",
    "execute if entity @e[type=bee,x=5,y=-61,z=6,dx=3,dy=3,dz=3]",
    "setblock 6 -60 8 minecraft:air",
    "setblock 6 -60 3 minecraft:beehive[facing=west]",
    "data merge block 6 -60 3 {bees:[{entity_data:{id:\"minecraft:bee\",NoAI:1b,Silent:1b},ticks_in_hive:0,min_ticks_in_hive:2400}]}",
    "data get block 6 -60 3 bees",
    "kill @e[type=bee]",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios((vanilla, None), (ours, None), GROUP, &[(OPERATOR, burn)])
}

fn hive(pos: [i32; 3], bees: usize) -> String {
    let [x, y, z] = pos;
    let bees = vec![BEE; bees].join(",");
    format!("setblock {x} {y} {z} minecraft:beehive[facing=west]{{bees:[{bees}]}}")
}

fn burn(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    run(session, FIELD);
    run(session, &[&hive(BLASTED, 2)]);
    step_ticks_at_once(session, BLAST_TICKS);
    run(session, BLAST_CHECKS);
    run(session, BESIDE_FIRE);
    run(session, &[&hive(PLACED_BESIDE, 1)]);
    run(session, BESIDE_CHECKS);
    run(
        session,
        &[&format!("data merge block 6 -60 7 {{bees:[{BEE}]}}")],
    );
    run(session, MERGE_CHECKS);
}
