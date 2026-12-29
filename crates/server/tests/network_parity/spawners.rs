use std::net::SocketAddr;

use super::commands::{run, step_ticks_at_once};
use super::join::Session;
use super::placement::SETUP;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;
use super::spawned::type_id;

pub const GROUP: &str = "spawners";
const SPAWNERS: &[&str] = &[
    "gamerule mob_drops false",
    "tick freeze",
    "setblock 0 -60 6 stone",
    r#"setblock 2 -60 4 spawner{Delay:0s,MinSpawnDelay:5,MaxSpawnDelay:5,SpawnCount:2,MaxNearbyEntities:3,SpawnData:{entity:{id:"minecraft:pig",Pos:[2.5d,-60.0d,6.5d],NoAI:1b,Silent:1b}}}"#,
    r#"setblock 0 -60 4 spawner{Delay:0s,MinSpawnDelay:5,MaxSpawnDelay:5,SpawnData:{entity:{id:"minecraft:pig",Pos:[0.5d,-60.0d,6.5d],NoAI:1b,Silent:1b}}}"#,
    r#"setblock -2 -60 4 spawner{Delay:0s,MinSpawnDelay:5,MaxSpawnDelay:5,SpawnCount:1,SpawnData:{entity:{id:"minecraft:husk",Pos:[-2.5d,-60.0d,6.5d],NoAI:1b,Silent:1b},custom_spawn_rules:{block_light_limit:[0,15]}}}"#,
    r#"setblock -4 -60 4 spawner{Delay:0s,MinSpawnDelay:5,MaxSpawnDelay:5,SpawnCount:1,SpawnData:{entity:{id:"minecraft:husk",Pos:[-4.5d,-60.0d,6.5d],NoAI:1b,Silent:1b},custom_spawn_rules:{block_light_limit:{min_inclusive:5,max_inclusive:15}}}}"#,
    r#"setblock 4 -60 4 spawner{Delay:0s,MinSpawnDelay:7,MaxSpawnDelay:7,SpawnData:{entity:{id:"minecraft:nonexistent"}}}"#,
    r#"setblock -6 -60 4 spawner{Delay:0s,MinSpawnDelay:5,MaxSpawnDelay:5,SpawnCount:1,SpawnData:{entity:{id:"minecraft:husk",Pos:[-6.5d,-60.0d,6.5d],NoAI:1b,Silent:1b},equipment:{loot_table:"blocks/carved_pumpkin",slot_drop_chances:{head:0.5f}}}}"#,
    r#"setblock -8 -60 4 spawner{Delay:0s,MinSpawnDelay:5,MaxSpawnDelay:5,SpawnCount:1,SpawnData:{entity:{id:"minecraft:husk",Pos:[-8.5d,-60.0d,6.5d],NoAI:1b,Silent:1b},equipment:{loot_table:"minecraft:blocks/dirt",slot_drop_chances:0.25f}}}"#,
    r#"summon minecraft:spawner_minecart 6.5 -60 4.5 {Delay:0s,MinSpawnDelay:5,MaxSpawnDelay:5,SpawnCount:1,SpawnData:{entity:{id:"minecraft:pig",Pos:[6.5d,-60.0d,6.5d],NoAI:1b,Silent:1b}},SpawnPotentials:[{data:{entity:{id:"minecraft:pig",Pos:[6.5d,-60.0d,6.5d],NoAI:1b,Silent:1b}},weight:1}]}"#,
];
const CHECKS: &[&str] = &[
    "data get block 2 -60 4",
    "data get block 0 -60 4",
    "data get block -2 -60 4",
    "data get block -4 -60 4",
    "data get block 4 -60 4",
    "data get block -6 -60 4",
    "data get block -8 -60 4",
    r#"tellraw @s {"nbt":"equipment","entity":"@e[type=husk]"}"#,
    r#"tellraw @s {"nbt":"drop_chances","entity":"@e[type=husk]"}"#,
    r#"tellraw @s [{"nbt":"Delay","entity":"@e[type=spawner_minecart]"},{"nbt":"SpawnData","entity":"@e[type=spawner_minecart]"},{"nbt":"SpawnPotentials","entity":"@e[type=spawner_minecart]"},{"nbt":"SpawnCount","entity":"@e[type=spawner_minecart]"}]"#,
    r#"tellraw @s {"nbt":"Pos","entity":"@e[type=!player]"}"#,
];
const CLEANUP: &[&str] = &[
    "fill -8 -60 4 4 -60 6 air",
    "gamerule entity_drops false",
    "kill @e[type=!player]",
    "gamerule entity_drops true",
];
const DYING: u64 = 21;

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        GROUP,
        &[(OPERATOR, spawn_from_spawners)],
    )
}

fn spawn_from_spawners(session: &mut Session) {
    session
        .transcript
        .hidden_mover_kinds
        .push(type_id("minecraft:spawner_minecart"));
    run(session, SETUP);
    run(session, SPAWNERS);
    step_ticks_at_once(session, 1);
    run(session, CHECKS);
    step_ticks_at_once(session, 6);
    run(session, CHECKS);
    run(session, CLEANUP);
    step_ticks_at_once(session, DYING);
    run(session, &["tick unfreeze"]);
}
