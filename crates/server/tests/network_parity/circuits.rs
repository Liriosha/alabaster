use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play;

use super::commands::run;
use super::hoppers;
use super::join::Session;
use super::players::OPERATOR;
use super::pushing;
use super::scenario::compare_scenarios;

const SETTLE: Duration = Duration::from_millis(1200);
const BURNOUT_SETTLE: Duration = Duration::from_millis(2500);

const WIRES: &[&str] = &[
    "fill 60 -60 52 70 -60 52 redstone_wire",
    "setblock 59 -60 52 redstone_block",
    "setblock 71 -60 52 redstone_lamp",
    "setblock 65 -60 52 air",
    "setblock 65 -60 52 redstone_wire",
    "setblock 59 -60 52 air",
    "setblock 59 -60 52 lever[face=floor,powered=true]",
    "setblock 59 -60 52 air",
    "setblock 60 -60 55 stone",
    "setblock 60 -59 55 redstone_wire",
    "setblock 61 -60 55 redstone_wire",
    "setblock 62 -60 55 redstone_wire",
    "setblock 61 -60 56 redstone_wire",
    "setblock 61 -60 54 redstone_wire",
    "setblock 61 -59 55 glass",
    "setblock 61 -59 55 stone",
    "setblock 63 -60 55 redstone_torch",
    "setblock 61 -59 55 air",
    "setblock 59 -59 55 redstone_block",
    "setblock 59 -59 55 air",
    "setblock 66 -60 55 redstone_wire strict",
    "setblock 67 -60 55 redstone_block strict",
    "setblock 66 -60 54 stone",
    "setblock 66 -60 55 air",
];

const TORCHES: &[&str] = &[
    "setblock 60 -60 58 stone",
    "setblock 60 -59 58 redstone_torch",
    "setblock 61 -60 58 redstone_wall_torch[facing=east]",
    "setblock 62 -60 58 redstone_wire",
    "setblock 60 -58 58 redstone_lamp",
    "setblock 59 -60 58 redstone_block",
    "setblock 59 -60 58 air",
    "setblock 61 -60 58 air",
];

const BURNOUT_SETUP: &[&str] = &[
    "setblock 60 -60 61 stone",
    "fill 61 -60 62 61 -60 63 redstone_wire",
    "fill 58 -60 63 60 -60 63 redstone_wire",
    "fill 58 -60 61 58 -60 62 redstone_wire",
    "setblock 59 -60 61 redstone_wire",
];
const BURNOUT: &str = "setblock 61 -60 61 redstone_wall_torch[facing=east]";
const BURNOUT_CLEANUP: &str = "setblock 61 -60 61 air";

const REPEATERS: &[&str] = &[
    "setblock 60 -60 66 repeater[facing=west]",
    "setblock 61 -60 66 redstone_lamp",
    "setblock 59 -60 66 redstone_block",
    "setblock 59 -60 66 air",
    "setblock 60 -60 66 repeater[facing=west,delay=3]",
    "setblock 59 -60 66 redstone_block",
    "setblock 60 -60 68 redstone_block",
    "setblock 60 -60 67 repeater[facing=south]",
    "setblock 59 -60 66 air",
    "setblock 60 -60 68 air",
    "setblock 59 -60 66 redstone_block",
    "fill 62 -60 66 66 -60 66 redstone_wire",
    "setblock 67 -60 66 repeater[facing=west]",
    "setblock 68 -60 66 repeater[facing=west,delay=2]",
    "setblock 69 -60 66 redstone_wire",
    "setblock 59 -60 66 air",
];

const COMPARATORS: &[&str] = &[
    "setblock 60 -60 70 chest[facing=north]",
    "setblock 61 -60 70 comparator[facing=west]",
    "fill 62 -60 70 66 -60 70 redstone_wire",
    "data merge block 60 -60 70 {Items:[{Slot:0b,id:\"minecraft:stone\",count:64}]}",
    "data merge block 60 -60 70 {Items:[{Slot:0b,id:\"minecraft:stone\",count:64},{Slot:1b,id:\"minecraft:ender_pearl\",count:16},{Slot:2b,id:\"minecraft:diamond_sword\",count:1}]}",
    "setblock 60 -59 70 stone",
    "setblock 60 -59 70 air",
    "setblock 61 -60 71 redstone_block",
    "setblock 61 -60 70 comparator[facing=west,mode=subtract]",
    "setblock 61 -60 71 air",
    "setblock 61 -60 69 repeater[facing=north,powered=true]",
    "setblock 61 -60 69 air",
    "setblock 59 -60 70 chest[facing=north,type=left]{Items:[{Slot:0b,id:\"minecraft:stone\",count:64},{Slot:1b,id:\"minecraft:stone\",count:64}]}",
    "data merge block 60 -60 70 {Items:[{Slot:0b,id:\"minecraft:stone\",count:64}]}",
    "setblock 59 -59 70 stone",
    "data merge block 60 -60 70 {Items:[{Slot:0b,id:\"minecraft:stone\",count:32}]}",
    "setblock 59 -59 70 air",
    "setblock 60 -60 70 air",
    "setblock 59 -60 70 air",
    "setblock 60 -60 73 cake[bites=2]",
    "setblock 61 -60 73 comparator[facing=west]",
    "setblock 62 -60 73 redstone_wire",
    "setblock 60 -60 73 cake[bites=5]",
    "setblock 64 -60 73 barrel{Items:[{Slot:3b,id:\"minecraft:stone\",count:20}]}",
    "setblock 65 -60 73 stone",
    "setblock 66 -60 73 comparator[facing=west]",
    "setblock 67 -60 73 redstone_lamp",
    "setblock 64 -60 73 dispenser{Items:[{Slot:3b,id:\"minecraft:stone\",count:64}]}",
    "setblock 60 -60 89 copper_golem_statue[facing=north]",
    "setblock 61 -60 89 comparator[facing=west]",
    "setblock 62 -60 89 redstone_lamp",
    "setblock 60 -60 89 air",
];

const SOURCES: &[&str] = &[
    "setblock 60 -60 76 observer[facing=west]",
    "setblock 61 -60 76 redstone_lamp",
    "setblock 59 -60 76 stone",
    "setblock 59 -60 76 oak_planks",
    "setblock 62 -60 76 observer[facing=west,powered=true]",
    "setblock 64 -60 76 target[power=9]",
    "setblock 65 -60 76 redstone_wire",
    "setblock 64 -59 76 stone_button[face=floor,powered=true]",
    "setblock 64 -59 76 air",
    "setblock 66 -59 76 oak_button[face=wall,facing=east,powered=true]",
    "setblock 65 -59 76 stone",
    "setblock 66 -59 76 oak_button[face=wall,facing=east,powered=true]",
    "setblock 66 -59 76 air",
    "setblock 69 -60 76 redstone_lamp",
    "setblock 68 -60 76 heavy_weighted_pressure_plate[power=7]",
    "setblock 68 -60 76 air",
    "setblock 70 -61 76 redstone_lamp",
    "setblock 70 -60 76 stone_pressure_plate[powered=true]",
    "setblock 70 -60 76 air",
];

const POWERED: &[&str] = &[
    "setblock 60 -60 80 note_block[note=7]",
    "setblock 59 -60 80 redstone_block",
    "setblock 59 -60 80 air",
    "setblock 60 -61 80 stone",
    "setblock 59 -60 80 redstone_block",
    "setblock 60 -59 80 stone",
    "setblock 59 -60 80 air",
    "setblock 59 -60 80 redstone_block",
    "setblock 62 -60 80 dispenser[facing=up]",
    "setblock 63 -60 80 redstone_block",
    "setblock 63 -60 80 air",
    "setblock 60 -60 83 oak_door[half=lower,facing=north]",
    "setblock 60 -59 83 oak_door[half=upper,facing=north]",
    "setblock 61 -60 83 redstone_block",
    "setblock 61 -60 83 air",
    "setblock 59 -59 83 redstone_block",
    "setblock 59 -59 83 air",
    "setblock 63 -60 83 oak_trapdoor",
    "setblock 64 -60 83 redstone_block",
    "setblock 64 -60 83 air",
    "setblock 66 -60 83 oak_fence_gate",
    "setblock 67 -60 83 redstone_block",
    "setblock 67 -60 83 air",
    "setblock 69 -60 83 redstone_lamp",
    "setblock 70 -60 83 redstone_torch",
];

const UNSUPPORTED: &[&str] = &[
    "setblock 60 -60 48 stone",
    "setblock 60 -59 48 redstone_wire",
    "setblock 60 -60 48 air strict",
    "setblock 61 -59 48 stone",
    "setblock 64 -60 48 stone",
    "setblock 64 -59 48 repeater[facing=west]",
    "setblock 64 -60 48 air strict",
    "setblock 65 -59 48 stone",
    "kill @e[type=item]",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "redstone",
        &[(OPERATOR, circuits)],
    )
}

pub fn compare_moving(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "redstone-moving",
        &[(OPERATOR, moving)],
    )
}

fn circuits(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    run(session, &["gamerule random_tick_speed 0"]);
    settle(session, WIRES);
    settle(session, TORCHES);
    settle(session, BURNOUT_SETUP);
    session.step(
        &format!("/{BURNOUT}"),
        &[play::chat_command(BURNOUT)],
        BURNOUT_SETTLE,
    );
    settle(session, &[BURNOUT_CLEANUP]);
    settle(session, REPEATERS);
    settle(session, COMPARATORS);
    session.transcript.scattered_drops = true;
    settle(session, UNSUPPORTED);
}

fn moving(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    run(session, &["gamerule random_tick_speed 0"]);
    settle(session, SOURCES);
    settle(session, POWERED);
    settle(session, pushing::PISTONS);
    settle(session, hoppers::HOPPERS);
}

fn settle(session: &mut Session, commands: &[&str]) {
    for command in commands {
        session.step(
            &format!("/{command}"),
            &[play::chat_command(command)],
            SETTLE,
        );
    }
}
