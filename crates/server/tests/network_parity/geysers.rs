use std::net::SocketAddr;

use super::commands::{run, step_ticks_at_once};
use super::interaction::Sequence;
use super::join::Session;
use super::placement::{CLEAR, RESTORE, SETUP, ground, hold, place};
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

const BASINS: &[&str] = &[
    "tick freeze",
    "fill -4 -60 3 4 -59 5 glass",
    "setblock 0 -62 4 magma_block",
    "setblock 0 -61 4 potent_sulfur",
    "setblock 2 -62 4 lava",
    "setblock 2 -61 4 potent_sulfur",
    "setblock -2 -61 4 potent_sulfur",
    "fill 0 -60 4 0 -59 4 air",
    "fill 2 -60 4 2 -59 4 air",
    "fill -2 -60 4 -2 -59 4 air",
];
const WATER: &[&str] = &[
    "setblock 0 -60 4 water",
    "setblock 2 -60 4 water",
    "fill -2 -60 4 -2 -59 4 water",
];
const RIDERS: &[&str] = &[
    r#"summon pig 2.5 -60 4.5 {NoAI:1b,Silent:1b,UUID:[I;6,6,6,6],DeathLootTable:"minecraft:empty"}"#,
    r#"summon pig -1.5 -59 4.5 {NoAI:1b,Silent:1b,UUID:[I;7,7,7,7],DeathLootTable:"minecraft:empty"}"#,
];
const CHECKS: &[&str] = &[
    "data get block 0 -61 4 countdown",
    "data get block 2 -61 4",
    r#"tellraw @s {"nbt":"active_effects","entity":"@e[type=pig,limit=1,sort=nearest,x=-1.5,y=-59,z=4.5]"}"#,
];
const CLEAN: &[&str] = &[
    "kill @e[type=pig]",
    CLEAR,
    "fill -4 -62 1 4 -62 6 dirt",
    RESTORE,
];
const PENDING_FLUID_TICKS: u64 = 35;
const LONG_STEP: u64 = 80;
const LONG_STEPS: usize = 8;

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "geysers",
        &[(OPERATOR, run_geysers)],
    )
}

fn run_geysers(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    let hand = Sequence::default();
    run(session, SETUP);
    place(session, &hand, "potent_sulfur", ground(3, 1));
    hold(session, "air");
    run(session, BASINS);
    run(session, WATER);
    run(session, RIDERS);
    step_ticks_at_once(session, 20);
    run(
        session,
        &["kill @e[type=pig,x=2.5,y=-60,z=4.5,distance=..3]"],
    );
    for _ in 0..LONG_STEPS {
        step_ticks_at_once(session, LONG_STEP);
    }
    run(session, CHECKS);
    run(session, CLEAN);
    step_ticks_at_once(session, PENDING_FLUID_TICKS);
    run(session, &["tick unfreeze"]);
}
