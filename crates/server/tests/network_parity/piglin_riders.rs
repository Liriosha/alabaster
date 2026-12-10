use std::time::Duration;

use super::commands::{self, step_ticks_in_phase, synced_command};
use super::join::Session;
use super::spawned::type_id;

const SETTLE: Duration = Duration::from_millis(1500);
const PIGLIN: &str = "minecraft:piglin";
const HOGLIN: &str = "minecraft:hoglin";
const CHICKEN: &str = "minecraft:chicken";

const PADDOCK: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule mob_drops false",
    "difficulty normal",
    "gamerule advance_time false",
    "time set noon",
    "tp @s 0.5 -60 0.5 -90 0",
    "tick freeze",
];
const SOW: &str = r#"summon hoglin 4.5 -60 -3.5 {UUID:[I;7,7,9,21],NoAI:1b,Silent:1b,PersistenceRequired:1b,Age:-24000,Tags:["sow"]}"#;
const HERD: &[&str] = &[
    r#"summon hoglin 4.5 -60 3.5 {UUID:[I;7,7,9,22],NoAI:1b,Silent:1b,PersistenceRequired:1b,Age:-24000,Tags:["boar"],Passengers:[{id:"minecraft:chicken",UUID:[I;7,7,9,23],NoAI:1b,Silent:1b,PersistenceRequired:1b,Tags:["hen"]}]}"#,
    r#"summon piglin 1.5 -60 -3.5 {UUID:[I;7,7,9,24],Silent:1b,PersistenceRequired:1b,IsBaby:1b,Tags:["jockey"],attributes:[{id:"minecraft:movement_speed",base:0.0d}]}"#,
    r#"summon piglin 1.5 -60 3.5 {UUID:[I;7,7,9,25],Silent:1b,PersistenceRequired:1b,IsBaby:1b,Tags:["climber"],attributes:[{id:"minecraft:movement_speed",base:0.0d}]}"#,
    r#"summon piglin 1.5 -60 -6.5 {UUID:[I;7,7,9,26],Silent:1b,PersistenceRequired:1b,IsBaby:1b,Tags:["tower"],attributes:[{id:"minecraft:movement_speed",base:0.0d}]}"#,
];
const WARM_UP: u64 = 5;
const MOUNTS: &[&str] = &[
    "ride @e[tag=jockey,limit=1] mount @e[tag=sow,limit=1]",
    "ride @e[tag=climber,limit=1] mount @e[tag=boar,limit=1]",
    "ride @e[tag=tower,limit=1] mount @e[tag=sow,limit=1]",
];
const MOUNTED: &[&str] = &[
    "execute as @e[tag=jockey] on vehicle run data get entity @s UUID",
    "execute as @e[tag=climber] on vehicle run data get entity @s UUID",
    "execute as @e[tag=tower] on vehicle run data get entity @s UUID",
];
const SETTLING: u64 = 2;
const RIDDEN: &[&str] = &[
    "execute as @e[tag=jockey] on vehicle run data get entity @s UUID",
    "execute as @e[tag=climber] on vehicle run data get entity @s UUID",
    "execute as @e[tag=tower] on vehicle run data get entity @s UUID",
    "data get entity @e[tag=jockey,limit=1] Pos",
    "data get entity @e[tag=tower,limit=1] Pos",
];
const GONE: &[&str] = &[
    "kill @e[type=piglin]",
    "kill @e[type=hoglin]",
    "kill @e[type=chicken]",
];
const DYING_TICKS: u64 = 25;
const THAW: &[&str] = &["tick unfreeze"];

pub fn riders(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    session.transcript.mask_mob_heads = true;
    session.transcript.hidden_mover_kinds.extend([
        type_id(PIGLIN),
        type_id(HOGLIN),
        type_id(CHICKEN),
    ]);
    commands::run(session, PADDOCK);
    let summoned = synced_command(session, SOW, SETTLE);
    commands::run(session, HERD);
    step_ticks_in_phase(session, summoned, WARM_UP);
    commands::run(session, MOUNTS);
    commands::run(session, MOUNTED);
    step_ticks_in_phase(session, summoned, SETTLING);
    commands::run(session, RIDDEN);
    session.transcript.hide_system_chat = true;
    commands::run(session, GONE);
    step_ticks_in_phase(session, summoned, DYING_TICKS);
    commands::run(session, THAW);
}
