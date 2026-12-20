use std::net::SocketAddr;
use std::time::Duration;

use super::commands::{
    self, command_in_phase, step_ticks_at_once, step_ticks_in_phase, step_ticks_on_sync,
    synced_command,
};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scattered_scenarios;
use super::waits::STEP;

const SETTLE: Duration = Duration::from_millis(1500);
const SETUP: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamemode creative",
    "tp @s 24.5 -60 35.5 0 0",
    "tick freeze",
];
const GENERATOR: &[&str] = &[
    "fill 20 -61 20 24 -61 20 air",
    "setblock 22 -62 20 air",
    "fill 21 -61 21 21 -61 27 air",
    "setblock 21 -61 19 piston[facing=south]",
    "setblock 24 -61 20 water",
];
const WATER_FLOW_TICKS: u64 = 20;
const LAVA: &[&str] = &["setblock 20 -61 20 lava"];
const LAVA_FLOW_TICKS: u64 = 40;
const PUSH: &[&str] = &["setblock 21 -61 18 redstone_block"];
const PUSH_TICKS: u64 = 4;
const RELEASE: &[&str] = &["setblock 21 -61 18 air"];
const PUSHES: usize = 4;
const GENERATED: &[&str] = &[
    "execute if block 21 -61 20 minecraft:cobblestone",
    "execute if block 21 -61 24 minecraft:cobblestone",
    "execute if block 21 -61 25 minecraft:air",
    "execute if block 20 -61 20 minecraft:lava",
];
const STREAM: &[&str] = &[
    "fill 19 -60 29 28 -60 29 glass",
    "fill 19 -60 31 28 -60 31 glass",
    "setblock 19 -60 30 glass",
    "setblock 28 -60 30 glass",
    "setblock 28 -61 30 chest[facing=west]",
    "setblock 27 -61 30 hopper[facing=east]",
    "setblock 20 -60 30 water",
];
const FIRST_DROP: &str = r#"summon item 20.5 -59.9 30.5 {Item:{id:"minecraft:cobblestone",count:8},Motion:[0.0d,0.0d,0.0d]}"#;
const DROPS: &[&str] = &[
    r#"summon item 21.5 -59.9 30.5 {Item:{id:"minecraft:wheat",count:3},Motion:[0.0d,0.0d,0.0d]}"#,
    r#"summon item 23.5 -59.9 30.5 {Item:{id:"minecraft:cobblestone",count:5},Motion:[0.0d,0.0d,0.0d]}"#,
];
const STREAM_TICKS: u64 = 300;
const COLLECTED: &[&str] = &[
    "data get block 28 -61 30 Items",
    "execute unless entity @e[type=item]",
];
const SMELTER: &[&str] = &[
    "setblock 20 -60 40 furnace[facing=north]",
    "setblock 21 -61 40 chest[facing=north]",
    "setblock 20 -61 40 hopper[facing=east]",
    "setblock 21 -60 40 hopper[facing=west]",
    r#"setblock 21 -59 40 chest[facing=north]{Items:[{Slot:0b,id:"minecraft:coal",count:1}]}"#,
    "setblock 20 -59 40 hopper[facing=down]",
    r#"setblock 20 -58 40 chest[facing=north]{Items:[{Slot:0b,id:"minecraft:raw_iron",count:3}]}"#,
];
const SMELT_TICKS: u64 = 120;
const SMELT_STEPS: usize = 6;
const SMELTED: &[&str] = &[
    "data get block 21 -61 40 Items",
    "data get block 20 -60 40 RecipesUsed",
    "data get block 20 -60 40 lit_time_remaining",
    "execute if block 20 -60 40 minecraft:furnace[lit=true]",
];
const SORTER: &[&str] = &[
    "setblock 21 -59 49 chest[facing=south]",
    "setblock 21 -59 50 hopper[facing=north]",
    "setblock 22 -60 50 stone",
    "setblock 22 -59 50 redstone_torch",
    "setblock 21 -59 51 stone",
    "setblock 21 -59 52 stone",
    "setblock 22 -60 52 stone",
    "setblock 21 -58 52 redstone_wire",
    "setblock 22 -59 52 redstone_wire",
    "setblock 22 -60 51 redstone_wire",
    "setblock 21 -58 51 comparator[facing=north]",
    r#"setblock 21 -58 50 hopper[facing=north]{Items:[{Slot:0b,id:"minecraft:iron_ingot",count:41},{Slot:1b,id:"minecraft:stick",count:1,components:{"minecraft:custom_name":"filter"}},{Slot:2b,id:"minecraft:stick",count:1,components:{"minecraft:custom_name":"filter"}},{Slot:3b,id:"minecraft:stick",count:1,components:{"minecraft:custom_name":"filter"}},{Slot:4b,id:"minecraft:stick",count:1,components:{"minecraft:custom_name":"filter"}}]}"#,
    "setblock 23 -57 50 chest[facing=west]",
    "setblock 22 -57 50 hopper[facing=east]",
    "setblock 21 -57 50 hopper[facing=east]",
    "setblock 20 -57 50 hopper[facing=east]",
];
const SORTER_SETTLE_TICKS: u64 = 10;
const SORTED_INPUT: &[&str] = &[
    r#"setblock 20 -56 50 chest[facing=north]{Items:[{Slot:0b,id:"minecraft:iron_ingot",count:3},{Slot:1b,id:"minecraft:cobblestone",count:2},{Slot:2b,id:"minecraft:iron_ingot",count:1}]}"#,
];
const SORT_TICKS: u64 = 300;
const SORTED: &[&str] = &[
    "data get block 21 -59 49 Items",
    "data get block 23 -57 50 Items",
    "data get block 21 -58 50 Items",
    "execute if block 22 -59 50 minecraft:redstone_torch[lit=true]",
];
const COOP: &[&str] = &[
    "fill 19 -60 59 24 -59 61 glass",
    "setblock 20 -61 60 hopper[facing=east]",
    "setblock 21 -61 60 chest[facing=west]",
    "setblock 20 -60 60 stonecutter",
    "setblock 20 -59 60 lava_cauldron",
    "setblock 23 -61 60 hopper[facing=east]",
    "setblock 24 -61 60 chest[facing=west]",
    "setblock 23 -60 60 stonecutter",
    "setblock 23 -59 60 air",
];
const COOP_SETTLE_TICKS: u64 = 10;
const CHICK: &str = "summon chicken 20.5 -59.4375 60.5 {NoAI:1b,Age:-60,DeathLootTableSeed:7L}";
const LAYER: &str = "summon chicken 23.5 -59.4375 60.5 {NoAI:1b,EggLayTime:40}";
const CHICK_TICKS: u64 = 30;
const STILL_CHICK: &[&str] =
    &["execute if entity @e[type=chicken,x=20.5,y=-59.4375,z=60.5,distance=..0.5]"];
const GROWN_TICKS: u64 = 200;
const COOKED: &[&str] = &[
    "data get block 21 -61 60 Items",
    "data get block 24 -61 60 Items",
    "execute unless entity @e[type=chicken,x=20.5,y=-59.4375,z=60.5,distance=..1]",
    "execute if entity @e[type=chicken,x=23.5,y=-59.4375,z=60.5,distance=..0.5]",
    "execute unless entity @e[type=item]",
];
const DUPER: &[&str] = &[
    "setblock 21 -58 70 slime_block",
    "setblock 22 -58 70 tnt",
    "setblock 23 -58 70 slime_block",
    "setblock 23 -58 71 slime_block",
    "setblock 22 -58 71 dead_tube_coral_wall_fan[facing=west,waterlogged=false]",
    "setblock 22 -59 70 redstone_block strict",
    "setblock 20 -58 70 piston[facing=east]",
];
const FIRE: &str = "setblock 19 -58 70 redstone_block";
const DUPE_TICKS: u64 = 10;
const DUPED: &[&str] = &[
    "execute if block 23 -58 70 minecraft:tnt",
    "execute if block 22 -58 71 minecraft:air",
    "execute if entity @e[type=tnt]",
    "kill @e[type=tnt]",
];
const RAIL_RIDE: &[&str] = &[
    "setblock 21 -59 80 slime_block",
    "setblock 22 -59 80 slime_block",
    "setblock 21 -58 80 slime_block",
    "setblock 22 -58 80 rail",
    "setblock 20 -58 80 piston[facing=east]",
];
const RAIL_FIRE: &[&str] = &["setblock 19 -58 80 redstone_block"];
const RAIL_TICKS: u64 = 10;
const RAIL_CARRIED: &[&str] = &[
    "execute if block 23 -58 80 minecraft:rail",
    r#"execute if entity @e[type=item,nbt={Item:{id:"minecraft:rail"}}]"#,
    "kill @e[type=item]",
];
const PICKUPS: &[&str] = &[
    r#"summon item 16.5 -47.5 16.5 {Item:{id:"minecraft:stone",count:1},NoGravity:1b,Motion:[0.0d,0.0d,0.0d]}"#,
    r#"summon item 15.95 -47.5 16.5 {Item:{id:"minecraft:dirt",count:1},NoGravity:1b,Motion:[0.0d,0.0d,0.0d]}"#,
    r#"summon item 16.5 -48.25 16.5 {Item:{id:"minecraft:sand",count:1},NoGravity:1b,Motion:[0.0d,0.0d,0.0d]}"#,
    r#"summon item 16.5 -47.5 15.95 {Item:{id:"minecraft:gravel",count:1},NoGravity:1b,Motion:[0.0d,0.0d,0.0d]}"#,
    r#"summon item 16.7 -47.3 16.7 {Item:{id:"minecraft:oak_log",count:1},NoGravity:1b,Motion:[0.0d,0.0d,0.0d]}"#,
    "setblock 16 -49 16 hopper[facing=down]",
];
const PICKUP_TICKS: u64 = 60;
const PICKED: &[&str] = &[
    "data get block 16 -49 16 Items",
    "execute unless entity @e[type=item]",
];
const ELEVATOR: &[&str] = &[
    "fill 29 -61 89 31 -54 91 glass",
    "setblock 30 -61 90 soul_sand",
    "fill 30 -60 90 30 -55 90 water",
];
const ELEVATOR_SETTLE_TICKS: u64 = 40;
const RIDERS: &[&str] = &[
    r#"summon item 30.5 -59.8 90.5 {Item:{id:"minecraft:bone",count:1},Motion:[0.0d,0.0d,0.0d]}"#,
    r#"summon item 30.5 -58.5 90.5 {Item:{id:"minecraft:string",count:1},Motion:[0.0d,0.0d,0.0d]}"#,
    r#"summon item 30.5 -57.2 90.5 {Item:{id:"minecraft:arrow",count:1},Motion:[0.0d,0.0d,0.0d]}"#,
];
const RIDE_TICKS: [u64; 3] = [3, 4, 20];
const RIDING: &[&str] = &[
    "execute if entity @e[type=item,x=29,y=-58,z=89,dx=2,dy=1,dz=2]",
    "execute if entity @e[type=item,x=29,y=-56,z=89,dx=2,dy=1,dz=2]",
    "execute if entity @e[type=item,x=29,y=-55,z=89,dx=2,dy=0.9,dz=2]",
];
const OLDER_STACK: &str = r#"summon item 40.5 -59.5 20.5 {Item:{id:"minecraft:cobblestone",count:10},NoGravity:1b,Motion:[0.0d,0.0d,0.0d]}"#;
const YOUNGER_STACK: &str = r#"summon item 40.8 -59.5 20.5 {Item:{id:"minecraft:cobblestone",count:20},NoGravity:1b,Motion:[0.0d,0.0d,0.0d]}"#;
const STACK_GAP_TICKS: u64 = 10;
const MERGE_STEPS: [u64; 3] = [29, 1, 1];
const MERGING: &[&str] = &[
    "execute if entity @e[type=item]",
    "execute if entity @e[type=item,x=40.8,y=-59.5,z=20.5,distance=..0.01]",
    "data get entity @e[type=item,limit=1] Item.count",
    "data get entity @e[type=item,limit=1] Age",
];
const HOPPER_LINE: &[&str] = &[
    "setblock 44 -60 20 chest[facing=west]",
    "setblock 43 -60 20 hopper[facing=east]",
    "setblock 42 -60 20 hopper[facing=east]",
    "setblock 41 -60 20 hopper[facing=east]",
];
const LINE_INPUT: &[&str] = &[
    r#"setblock 41 -59 20 chest[facing=north]{Items:[{Slot:0b,id:"minecraft:cobblestone",count:5}]}"#,
];
const LINE_STEPS: [u64; 4] = [10, 10, 10, 30];
const LINE_READ: &[&str] = &[
    "data get block 44 -60 20 Items",
    "data get block 42 -60 20 TransferCooldown",
];
const RESAVE: &[&str] = &[
    "setblock 24 -50 20 minecraft:stone",
    "setblock 24 -50 20 minecraft:air",
    "setblock 24 -50 40 minecraft:stone",
    "setblock 24 -50 40 minecraft:air",
    "setblock 24 -50 50 minecraft:stone",
    "setblock 24 -50 50 minecraft:air",
    "setblock 24 -50 70 minecraft:stone",
    "setblock 24 -50 70 minecraft:air",
    "setblock 24 -50 80 minecraft:stone",
    "setblock 24 -50 80 minecraft:air",
    "setblock 17 -50 17 minecraft:stone",
    "setblock 17 -50 17 minecraft:air",
    "setblock 28 -50 88 minecraft:stone",
    "setblock 28 -50 88 minecraft:air",
    "setblock 40 -50 20 minecraft:stone",
    "setblock 40 -50 20 minecraft:air",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scattered_scenarios((vanilla, None), (ours, None), "farms", &[(OPERATOR, farms)])
}

fn farms(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    commands::run(session, SETUP);
    generator(session);
    stream(session);
    smelter(session);
    sorter(session);
    coop(session);
    duper(session);
    rail_ride(session);
    pickups(session);
    elevator(session);
    merging(session);
    hopper_line(session);
    commands::run(session, RESAVE);
}

fn merging(session: &mut Session) {
    commands::run(session, &[OLDER_STACK]);
    step_ticks_at_once(session, STACK_GAP_TICKS);
    commands::run(session, &[YOUNGER_STACK]);
    for ticks in MERGE_STEPS {
        step_ticks_at_once(session, ticks);
        commands::run(session, MERGING);
    }
    commands::run(session, &["kill @e[type=item]"]);
}

fn hopper_line(session: &mut Session) {
    commands::run(session, HOPPER_LINE);
    step_ticks_at_once(session, COOP_SETTLE_TICKS);
    commands::run(session, LINE_INPUT);
    for ticks in LINE_STEPS {
        step_ticks_at_once(session, ticks);
        commands::run(session, LINE_READ);
    }
}

fn elevator(session: &mut Session) {
    commands::run(session, ELEVATOR);
    step_ticks_at_once(session, ELEVATOR_SETTLE_TICKS);
    commands::run(session, RIDERS);
    for ticks in RIDE_TICKS {
        step_ticks_at_once(session, ticks);
        commands::run(session, RIDING);
    }
    commands::run(session, &["kill @e[type=item]"]);
}

fn rail_ride(session: &mut Session) {
    commands::run(session, RAIL_RIDE);
    commands::run(session, RAIL_FIRE);
    step_ticks_at_once(session, RAIL_TICKS);
    commands::run(session, RAIL_CARRIED);
}

fn pickups(session: &mut Session) {
    commands::run(session, PICKUPS);
    step_ticks_at_once(session, PICKUP_TICKS);
    commands::run(session, PICKED);
}

fn duper(session: &mut Session) {
    commands::run(session, DUPER);
    let sync = synced_command(session, FIRE, STEP);
    step_ticks_on_sync(session, sync + 1, DUPE_TICKS);
    commands::run(session, DUPED);
}

fn coop(session: &mut Session) {
    commands::run(session, COOP);
    step_ticks_at_once(session, COOP_SETTLE_TICKS);
    let summoned = synced_command(session, CHICK, SETTLE);
    command_in_phase(session, summoned, LAYER, SETTLE);
    step_ticks_in_phase(session, summoned, CHICK_TICKS);
    commands::run(session, STILL_CHICK);
    step_ticks_in_phase(session, summoned, GROWN_TICKS);
    commands::run(session, COOKED);
}

fn generator(session: &mut Session) {
    commands::run(session, GENERATOR);
    step_ticks_at_once(session, WATER_FLOW_TICKS);
    commands::run(session, LAVA);
    step_ticks_at_once(session, LAVA_FLOW_TICKS);
    for _ in 0..PUSHES {
        commands::run(session, PUSH);
        step_ticks_at_once(session, PUSH_TICKS);
        commands::run(session, RELEASE);
        step_ticks_at_once(session, LAVA_FLOW_TICKS);
    }
    commands::run(session, GENERATED);
}

fn stream(session: &mut Session) {
    commands::run(session, STREAM);
    step_ticks_at_once(session, WATER_FLOW_TICKS);
    let summoned = synced_command(session, FIRST_DROP, SETTLE);
    for drop in DROPS {
        command_in_phase(session, summoned, drop, SETTLE);
    }
    step_ticks_in_phase(session, summoned, STREAM_TICKS);
    commands::run(session, COLLECTED);
}

fn smelter(session: &mut Session) {
    commands::run(session, SMELTER);
    for _ in 0..SMELT_STEPS {
        step_ticks_at_once(session, SMELT_TICKS);
    }
    commands::run(session, SMELTED);
}

fn sorter(session: &mut Session) {
    commands::run(session, SORTER);
    step_ticks_at_once(session, SORTER_SETTLE_TICKS);
    commands::run(session, SORTED_INPUT);
    step_ticks_at_once(session, SORT_TICKS);
    commands::run(session, SORTED);
}
