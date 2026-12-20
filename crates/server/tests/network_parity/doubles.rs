use std::net::SocketAddr;

use super::commands::{run, step_ticks_at_once};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

const WATER_SETTLE_TICKS: u64 = 6;
const SETUP: &[&str] = &["gamerule random_tick_speed 0", "gamerule block_drops false"];

const HALVES: &[&str] = &[
    "setblock 64 -60 52 tall_grass[half=lower]",
    "setblock 64 -59 52 tall_grass[half=upper]",
    "setblock 64 -59 52 air",
    "setblock 66 -60 52 sunflower[half=lower]",
    "setblock 66 -59 52 sunflower[half=upper]",
    "setblock 66 -60 52 air",
    "setblock 68 -60 52 large_fern[half=lower]",
    "setblock 68 -59 52 large_fern[half=upper]",
    "setblock 68 -61 52 dirt",
    "setblock 68 -61 52 stone",
    "setblock 70 -59 52 peony[half=upper]",
    "setblock 70 -60 52 peony[half=lower]",
    "setblock 70 -59 52 rose_bush[half=upper]",
    "setblock 72 -60 52 lilac[half=lower]",
    "setblock 72 -59 52 stone",
    "setblock 74 -60 52 pitcher_plant[half=lower]",
    "setblock 74 -59 52 pitcher_plant[half=upper]",
    "setblock 74 -60 52 pitcher_plant[half=upper]",
];

const SEAGRASS: &[&str] = &[
    "fill 63 -61 56 69 -57 60 glass",
    "fill 64 -60 57 68 -57 59 water",
    "setblock 65 -60 58 tall_seagrass[half=lower]",
    "setblock 65 -59 58 tall_seagrass[half=upper]",
    "setblock 65 -58 58 stone",
    "setblock 65 -59 58 water",
    "setblock 67 -60 58 tall_seagrass[half=lower]",
    "setblock 67 -59 58 tall_seagrass[half=upper]",
    "setblock 67 -61 58 magma_block",
    "setblock 67 -60 58 tall_seagrass[half=lower]",
    "setblock 67 -59 58 tall_seagrass[half=upper]",
    "setblock 66 -60 58 stone",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "doubles",
        &[(OPERATOR, halves)],
    )
}

fn halves(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    run(session, SETUP);
    run(session, HALVES);
    run(session, &["tick freeze"]);
    for command in SEAGRASS {
        run(session, &[command]);
        step_ticks_at_once(session, WATER_SETTLE_TICKS);
    }
}
