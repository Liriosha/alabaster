use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play;

use super::commands::run;
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

const WATER_SETTLE: Duration = Duration::from_millis(1500);
const LAVA_SETTLE: Duration = Duration::from_millis(3500);

const SETUP: &[&str] = &["gamerule random_tick_speed 0", "gamerule block_drops false"];

const WATER: &[&str] = &[
    "setblock 64 -60 52 water",
    "setblock 64 -60 52 air",
    "fill 72 -63 52 72 -61 52 air",
    "setblock 69 -60 52 water",
    "setblock 69 -60 52 stone",
    "setblock 64 -60 58 water",
    "setblock 66 -60 58 water",
    "gamerule water_source_conversion false",
    "setblock 70 -60 58 water",
    "setblock 72 -60 58 water",
    "gamerule water_source_conversion true",
    "fill 64 -60 58 72 -60 58 air",
    "fill 60 -58 62 62 -58 64 stone",
    "setblock 61 -57 63 water",
    "setblock 61 -57 63 air",
    "fill 60 -58 62 62 -58 64 air",
];

const WASHING: &[&str] = &[
    "setblock 66 -60 68 torch",
    "setblock 67 -60 68 poppy",
    "setblock 68 -60 68 redstone_wire",
    "setblock 66 -60 69 rail",
    "setblock 67 -60 69 oak_slab",
    "setblock 65 -60 68 water",
    "setblock 65 -60 68 air",
];

const WATERLOGGED: &[&str] = &[
    "setblock 64 -60 74 oak_slab[waterlogged=true]",
    "setblock 64 -60 74 oak_slab",
    "setblock 66 -60 74 oak_stairs[waterlogged=true]",
    "setblock 66 -60 74 stone",
    "setblock 70 -60 74 oak_fence",
    "setblock 69 -60 74 water",
    "setblock 71 -60 74 water",
    "setblock 70 -60 75 water",
    "fill 68 -60 73 72 -60 76 air",
    "setblock 64 -60 77 oak_slab[type=double]",
    "setblock 63 -60 77 water",
    "setblock 65 -60 77 water",
    "fill 62 -60 76 66 -60 78 air",
];

const LAVA: &[&str] = &[
    "setblock 80 -60 52 lava",
    "setblock 80 -60 52 air",
    "setblock 80 -60 58 lava",
    "setblock 84 -60 58 water",
    "fill 77 -60 55 87 -60 61 air",
    "fill 79 -60 65 81 -57 67 stone",
    "setblock 80 -60 66 water",
    "fill 80 -59 66 80 -58 66 air",
    "setblock 80 -57 66 lava",
    "fill 79 -60 65 81 -57 67 air",
    "setblock 80 -61 76 soul_soil",
    "setblock 79 -60 76 blue_ice",
    "setblock 80 -60 76 lava",
    "setblock 85 -60 76 torch",
    "setblock 83 -60 76 lava",
    "fill 79 -60 72 87 -60 80 air",
];

const BUBBLES: &[&str] = &[
    "fill 89 -61 51 91 -54 53 glass",
    "fill 90 -61 52 90 -55 52 air",
    "setblock 90 -61 52 magma_block",
    "fill 90 -60 52 90 -57 52 water",
    "setblock 90 -61 52 soul_sand",
    "setblock 90 -61 52 glass",
];

const BORDER: &[&str] = &[
    "tick freeze",
    "fill 14 -63 -1 16 -61 1 water",
    "setblock 15 -64 0 soul_sand",
    "fill 15 -63 0 15 -61 0 bubble_column[drag=false]",
];

const FROZEN: &[&str] = &[
    "setblock 64 -60 84 water",
    "setblock 70 -60 84 lava",
    "setblock 74 -60 84 oak_slab[waterlogged=true]",
    "setblock 65 -60 84 stone",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios((vanilla, None), (ours, None), "fluids", &[(OPERATOR, flow)])
}

fn flow(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    run(session, SETUP);
    settle(session, WATER, WATER_SETTLE);
    settle(session, WASHING, WATER_SETTLE);
    settle(session, WATERLOGGED, WATER_SETTLE);
    settle(session, LAVA, LAVA_SETTLE);
    settle(session, BUBBLES, WATER_SETTLE);
    run(session, BORDER);
    run(session, FROZEN);
}

fn settle(session: &mut Session, commands: &[&str], quiet: Duration) {
    for command in commands {
        session.step(
            &format!("/{command}"),
            &[play::chat_command(command)],
            quiet,
        );
    }
}
