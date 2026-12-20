use std::net::SocketAddr;

use super::commands::{run, step_ticks_at_once};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

const SETUP: &[&str] = &["gamerule random_tick_speed 0", "gamerule block_drops false"];

const RINGING: &[&str] = &[
    "setblock 64 -60 96 bell",
    "setblock 64 -59 96 redstone_block",
    "setblock 64 -59 96 air",
    "setblock 65 -60 96 lever[face=floor,powered=true]",
    "setblock 65 -60 96 air",
];

const HANGING: &[&str] = &[
    "setblock 66 -60 96 stone",
    "setblock 66 -59 96 bell[facing=east]",
    "setblock 66 -60 96 air",
    "setblock 68 -58 96 stone",
    "setblock 68 -59 96 bell[attachment=ceiling]",
    "setblock 68 -58 96 air",
    "setblock 70 -60 95 stone",
    "setblock 70 -60 96 bell[attachment=single_wall,facing=north]",
    "setblock 70 -60 97 stone",
    "setblock 70 -60 95 air",
    "setblock 70 -60 97 glass",
    "setblock 70 -60 97 air",
    "setblock 72 -60 95 stone",
    "setblock 72 -60 96 bell[attachment=double_wall,facing=south]",
    "setblock 72 -60 97 air",
];

const HEADS: &[&str] = &[
    "setblock 74 -60 96 dragon_head",
    "setblock 74 -59 96 redstone_block",
    "setblock 74 -59 96 air",
    "setblock 76 -60 96 piglin_wall_head[facing=south]",
    "setblock 76 -60 97 redstone_block",
    "setblock 78 -60 96 note_block",
    "setblock 78 -59 96 player_head{note_block_sound:\"minecraft:entity.cow.ambient\"}",
    "setblock 79 -60 96 redstone_block",
    "setblock 80 -60 96 note_block",
    "setblock 80 -59 96 player_head",
    "setblock 81 -60 96 redstone_block",
    "setblock 82 -60 96 note_block",
    "setblock 82 -59 96 creeper_head",
    "setblock 83 -60 96 redstone_block",
];

const GLOWING: &str =
    "execute if entity @e[type=pillager,nbt={active_effects:[{id:\"minecraft:glowing\"}]}]";

const RESONATING: &[&str] = &[
    "tick freeze",
    "summon pillager 90 -60 96 {NoAI:1b,Silent:1b,PersistenceRequired:1b}",
    "setblock 88 -60 96 bell",
    "setblock 86 -60 96 bell",
    "setblock 88 -59 96 redstone_block",
];
const FIRST_RESONANCE: u64 = 41;
const SECOND_BELL: &str = "setblock 86 -59 96 redstone_block";
const FIRST_GLOW: u64 = 10;
const SECOND_GLOW: u64 = 60;
const RESONATED: &[&str] = &["effect clear @e[type=pillager]", "tick unfreeze"];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios((vanilla, None), (ours, None), "bells", &[(OPERATOR, ring)])
}

fn ring(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    run(session, SETUP);
    run(session, RINGING);
    run(session, HANGING);
    run(session, HEADS);
    run(session, RESONATING);
    step_ticks_at_once(session, FIRST_RESONANCE);
    run(session, &[SECOND_BELL]);
    step_ticks_at_once(session, FIRST_GLOW);
    run(session, &[GLOWING]);
    step_ticks_at_once(session, SECOND_GLOW);
    run(session, &[GLOWING]);
    run(session, RESONATED);
}
