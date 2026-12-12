use std::net::SocketAddr;

use super::commands::{run, step_ticks_at_once};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

pub const GROUP: &str = "mob-insides";

const SYNC_TICKS: u64 = 6;
const INSIDE_TICKS: u64 = 2;
const DYING_TICKS: u64 = 25;

const FIELD: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule block_drops false",
    "gamerule mob_griefing false",
    "difficulty easy",
    "tp @s 0.5 -60 0.5 0 0",
    "tick freeze",
    "setblock 8 -61 8 minecraft:farmland",
    "setblock 8 -60 8 minecraft:wheat",
    "setblock 8 -61 14 minecraft:farmland",
    "setblock 8 -60 14 minecraft:pitcher_crop",
];
const MOBS: &[&str] = &[
    "summon ravager 8.5 -60 8.5 {NoAI:1b,Silent:1b}",
    "summon bee 2.5 -60 8.5 {NoAI:1b,Silent:1b,Tags:[\"open\"]}",
    "summon bee 2.5 -60 11.5 {NoAI:1b,Silent:1b,Tags:[\"closed\"]}",
];
const FLOWERS: &[&str] = &[
    "setblock 2 -60 8 minecraft:open_eyeblossom",
    "setblock 2 -60 11 minecraft:closed_eyeblossom",
];
const UNGRIEFED: &[&str] = &[
    "execute if block 8 -60 8 minecraft:wheat",
    "data get entity @e[type=bee,tag=open,limit=1] active_effects",
    "data get entity @e[type=bee,tag=closed,limit=1] active_effects",
    "gamerule mob_griefing true",
];
const TRAMPLED: &[&str] = &[
    "execute if block 8 -60 8 minecraft:air",
    "tp @e[type=ravager] 8.5 -60 14.5",
];
const PITCHER_TRAMPLED: &[&str] = &[
    "execute if block 8 -60 14 minecraft:air",
    "data get entity @e[type=bee,tag=open,limit=1] active_effects",
    "kill @e[type=!player]",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios((vanilla, None), (ours, None), GROUP, &[(OPERATOR, walk_in)])
}

fn walk_in(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    run(session, FIELD);
    for mob in MOBS {
        run(session, &[mob]);
        step_ticks_at_once(session, SYNC_TICKS);
    }
    run(session, FLOWERS);
    step_ticks_at_once(session, INSIDE_TICKS);
    run(session, UNGRIEFED);
    step_ticks_at_once(session, INSIDE_TICKS);
    run(session, TRAMPLED);
    step_ticks_at_once(session, INSIDE_TICKS);
    run(session, PITCHER_TRAMPLED);
    step_ticks_at_once(session, DYING_TICKS);
}
