use std::net::SocketAddr;
use std::time::Duration;

use super::commands::{self, step_ticks_in_phase, synced_command};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scattered_scenarios;
use super::spawned::type_id;

pub const GROUP: &str = "riders";

const SETTLE: Duration = Duration::from_millis(1500);
const DYING_TICKS: u64 = 25;
const TEMPTED_TICKS: u64 = 20;
const HELD_TICKS: u64 = 40;
const APPROACH_TICKS: u64 = 30;
const STUCK_TICKS: u64 = 100;
const ZOMBIE: &str = "minecraft:zombie";

const POOL: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule mob_drops false",
    "gamerule mob_griefing true",
    "gamerule advance_time false",
    "difficulty normal",
    "time set midnight",
    "gamemode creative @s",
    "clear @s",
    "tick freeze",
];

const LINEUP: &[&str] = &["tp @s 100.5 -60 96.5 0 0"];
const HERD: &str = concat!(
    r#"summon pig 100.5 -60 100.5 {UUID:[I;7,9,0,1],NoAI:1b,Silent:1b,Rotation:[0f,0f],Tags:["s0"],Passengers:["#,
    r#"{id:"minecraft:spider",UUID:[I;7,9,1,1],Rotation:[0f,0f],Silent:1b,Tags:["s1"],Passengers:[{id:"minecraft:skeleton",UUID:[I;7,9,1,2],Rotation:[0f,0f],Silent:1b}]},"#,
    r#"{id:"minecraft:spider",UUID:[I;7,9,2,1],Rotation:[0f,0f],Silent:1b,NoAI:1b,Tags:["s2"],Passengers:[{id:"minecraft:skeleton",UUID:[I;7,9,2,2],Rotation:[0f,0f],Silent:1b}]},"#,
    r#"{id:"minecraft:spider",UUID:[I;7,9,3,1],Rotation:[0f,0f],Silent:1b,Tags:["s3"],Passengers:[{id:"minecraft:slime",UUID:[I;7,9,3,2],Size:0,Rotation:[0f,0f],Silent:1b}]},"#,
    r#"{id:"minecraft:oak_boat",UUID:[I;7,9,4,1],Rotation:[0f,0f],Tags:["s4"],Passengers:[{id:"minecraft:zombie",UUID:[I;7,9,4,2],Rotation:[0f,0f],Silent:1b}]},"#,
    r#"{id:"minecraft:spider",UUID:[I;7,9,5,1],Rotation:[0f,0f],Silent:1b,Tags:["s5"],Passengers:[{id:"minecraft:armor_stand",UUID:[I;7,9,5,2],Rotation:[0f,0f]}]},"#,
    r#"{id:"minecraft:pig",UUID:[I;7,9,6,1],Rotation:[0f,0f],Silent:1b,Tags:["s6"],Passengers:[{id:"minecraft:zombie",UUID:[I;7,9,6,2],NoAI:1b,Rotation:[0f,0f],Silent:1b}]},"#,
    r#"{id:"minecraft:pig",UUID:[I;7,9,7,1],Rotation:[0f,0f],Silent:1b,Tags:["s7"],Passengers:[{id:"minecraft:slime",UUID:[I;7,9,7,2],Size:0,Rotation:[0f,0f],Silent:1b},{id:"minecraft:skeleton",UUID:[I;7,9,7,3],Rotation:[0f,0f],Silent:1b}]},"#,
    r#"{id:"minecraft:strider",UUID:[I;7,9,9,1],Rotation:[0f,0f],Silent:1b,Tags:["s9"],equipment:{saddle:{id:"minecraft:saddle"}},Passengers:[{id:"minecraft:zombified_piglin",UUID:[I;7,9,9,2],Rotation:[0f,0f],Silent:1b}]},"#,
    r#"{id:"minecraft:zombie_nautilus",UUID:[I;7,9,10,1],Rotation:[0f,0f],Silent:1b,Tags:["s10"],Passengers:[{id:"minecraft:drowned",UUID:[I;7,9,10,2],Rotation:[0f,0f],Silent:1b}]},"#,
    r#"{id:"minecraft:chicken",UUID:[I;7,9,11,1],Rotation:[0f,0f],Silent:1b,IsChickenJockey:1b,Tags:["s11"],Passengers:[{id:"minecraft:zombie",UUID:[I;7,9,11,2],IsBaby:1b,Rotation:[0f,0f],Silent:1b}]},"#,
    r#"{id:"minecraft:ravager",UUID:[I;7,9,12,1],Rotation:[0f,0f],Silent:1b,Tags:["s12"],Passengers:[{id:"minecraft:pillager",UUID:[I;7,9,12,2],Rotation:[0f,0f],Silent:1b}]}"#,
    "]}",
);
const CONTROLLERS: &[&str] = &[
    r#"execute as @e[tag=s0] on controller run tellraw @a {selector:"@s"}"#,
    r#"execute as @e[tag=s1] on controller run tellraw @a {selector:"@s"}"#,
    r#"execute as @e[tag=s2] on controller run tellraw @a {selector:"@s"}"#,
    r#"execute as @e[tag=s3] on controller run tellraw @a {selector:"@s"}"#,
    r#"execute as @e[tag=s4] on controller run tellraw @a {selector:"@s"}"#,
    r#"execute as @e[tag=s5] on controller run tellraw @a {selector:"@s"}"#,
    r#"execute as @e[tag=s6] on controller run tellraw @a {selector:"@s"}"#,
    r#"execute as @e[tag=s7] on controller run tellraw @a {selector:"@s"}"#,
    r#"execute as @e[tag=s9] on controller run tellraw @a {selector:"@s"}"#,
    r#"execute as @e[tag=s10] on controller run tellraw @a {selector:"@s"}"#,
    r#"execute as @e[tag=s11] on controller run tellraw @a {selector:"@s"}"#,
    r#"execute as @e[tag=s12] on controller run tellraw @a {selector:"@s"}"#,
];

const PADDOCK: &[&str] = &[
    "tp @s 100.5 -60 116.5 180 0",
    "item replace entity @s weapon.mainhand with minecraft:carrot",
];
const HELD: &str = r#"summon pig 100.5 -60 110.5 {UUID:[I;7,9,20,1],Rotation:[0f,0f],Silent:1b,Passengers:[{id:"minecraft:zombie",UUID:[I;7,9,20,2],NoAI:1b,Rotation:[0f,0f],Silent:1b}]}"#;
const HELD_LOOKS: &[&str] = &[
    "data get entity 00000007-0000-0009-0000-001400000001 Pos",
    "data get entity 00000007-0000-0009-0000-001400000001 Rotation",
];

const NEST: &[&str] = &[
    "tp @s 120.5 -60 124.5 180 0",
    "item replace entity @s weapon.mainhand with minecraft:wheat_seeds",
    "fill 125 -60 119 127 -59 121 minecraft:glass",
    "setblock 126 -60 120 minecraft:turtle_egg",
    "setblock 126 -59 120 minecraft:air",
];
const JOCKEY: &str = r#"summon chicken 118.5 -60 120.5 {UUID:[I;7,9,30,1],Rotation:[-90f,0f],Silent:1b,IsChickenJockey:1b,Passengers:[{id:"minecraft:zombie",UUID:[I;7,9,30,2],IsBaby:1b,Rotation:[-90f,0f],Silent:1b}]}"#;
const JOCKEY_LOOKS: &[&str] = &[
    "data get entity 00000007-0000-0009-0000-001e00000001 Pos",
    "data get entity 00000007-0000-0009-0000-001e00000001 Rotation",
    "data get entity 00000007-0000-0009-0000-001e00000002 Pos",
    "execute if block 126 -60 120 minecraft:turtle_egg",
];

const CLEAR: &[&str] = &["kill @e[type=!player]"];
const UNFREEZE: &[&str] = &[
    "clear @s",
    "fill 125 -60 119 127 -59 121 minecraft:air",
    "tick unfreeze",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scattered_scenarios(
        (vanilla, None),
        (ours, None),
        GROUP,
        &[
            (OPERATOR, controllers),
            (OPERATOR, held),
            (OPERATOR, steered),
        ],
    )
}

fn controllers(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    commands::run(session, POOL);
    commands::run(session, LINEUP);
    let summoned = synced_command(session, HERD, SETTLE);
    commands::run(session, CONTROLLERS);
    commands::run(session, CLEAR);
    step_ticks_in_phase(session, summoned, DYING_TICKS);
    commands::run(session, UNFREEZE);
}

fn held(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    commands::run(session, POOL);
    commands::run(session, PADDOCK);
    let summoned = synced_command(session, HELD, SETTLE);
    step_ticks_in_phase(session, summoned, TEMPTED_TICKS);
    commands::run(session, HELD_LOOKS);
    step_ticks_in_phase(session, summoned, HELD_TICKS);
    commands::run(session, HELD_LOOKS);
    commands::run(session, CLEAR);
    step_ticks_in_phase(session, summoned, DYING_TICKS);
    commands::run(session, UNFREEZE);
}

fn steered(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    session.transcript.hidden_mover_kinds.push(type_id(ZOMBIE));
    commands::run(session, POOL);
    commands::run(session, NEST);
    let summoned = synced_command(session, JOCKEY, SETTLE);
    step_ticks_in_phase(session, summoned, APPROACH_TICKS);
    commands::run(session, JOCKEY_LOOKS);
    step_ticks_in_phase(session, summoned, STUCK_TICKS);
    commands::run(session, JOCKEY_LOOKS);
    commands::run(session, CLEAR);
    step_ticks_in_phase(session, summoned, DYING_TICKS);
    commands::run(session, UNFREEZE);
}
