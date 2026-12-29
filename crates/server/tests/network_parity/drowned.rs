use std::net::SocketAddr;
use std::time::Duration;

use super::commands::{self, step_ticks_in_phase, synced_command};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scattered_scenarios;

const SETTLE: Duration = Duration::from_millis(1500);
const POOL: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule mob_drops false",
    "difficulty normal",
    "gamerule advance_time false",
    "time set midnight",
    "gamemode creative",
    "tp @s 0.5 -60 0.5 -90 0",
    "tick freeze",
    "fill 4 -60 -2 6 -57 2 minecraft:glass hollow",
    "fill 5 -59 -1 5 -58 1 minecraft:water",
];
const WET: &str = r#"summon drowned 5.5 -59 -0.5 {NoAI:1b,Rotation:[0f,0f],Tags:["wet"]}"#;
const DRY: &[&str] = &[
    r#"summon drowned 2.5 -60 3.5 {NoAI:1b,Rotation:[90f,0f],Tags:["dry"]}"#,
    r#"summon drowned -1.5 -60 3.5 {NoAI:1b,Silent:1b,IsBaby:1b,CanBreakDoors:1b,Rotation:[45f,0f],equipment:{mainhand:{id:"minecraft:trident"},offhand:{id:"minecraft:nautilus_shell"}},drop_chances:{offhand:2.0f}}"#,
];
const SETTLE_TICKS: u64 = 2;
const HURTS: &[&str] = &[
    "damage @e[tag=wet,limit=1] 1 minecraft:generic",
    "damage @e[tag=dry,limit=1] 1 minecraft:generic",
    "execute if entity @e[type=drowned,nbt={IsBaby:1b,CanBreakDoors:1b,DrownedConversionTime:-1}]",
    "execute if entity @e[tag=wet,nbt={InWaterTime:-1}]",
];
const KILLS: &[&str] = &["kill @e[type=drowned]"];
const RESAVE: &[&str] = &[
    "setblock 5 -50 -1 minecraft:stone",
    "setblock 5 -50 -1 minecraft:air",
    "setblock 5 -50 1 minecraft:stone",
    "setblock 5 -50 1 minecraft:air",
];
const DYING_TICKS: u64 = 25;
const ZOMBIE: &str = r#"summon zombie 5.5 -59 0.5 {UUID:[I;7,7,4,1],Rotation:[0f,0f],attributes:[{id:"minecraft:movement_speed",base:0.0d}]}"#;
const HUSK: &[&str] = &[
    r#"summon husk 5.5 -59 1.5 {UUID:[I;7,7,4,2],Rotation:[0f,0f],attributes:[{id:"minecraft:movement_speed",base:0.0d}]}"#,
];
const SOAK_TICKS: u64 = 4;
const SOON: &[&str] = &[
    "execute as @e[type=zombie] run data merge entity @s {DrownedConversionTime:2}",
    "execute as @e[type=husk] run data merge entity @s {DrownedConversionTime:2}",
];
const CONVERT_TICKS: u64 = 3;
const CONVERTED: &[&str] = &[
    r#"execute if entity @e[type=drowned,nbt={attributes:[{id:"minecraft:knockback_resistance",modifiers:[{id:"minecraft:random_spawn_bonus"}]}]}]"#,
    r#"execute if entity @e[type=zombie,nbt={attributes:[{id:"minecraft:knockback_resistance",modifiers:[{id:"minecraft:random_spawn_bonus"}]}]}]"#,
    "execute unless entity @e[type=husk]",
];
const SILENCED: &[&str] = &[
    "execute as @e[type=!player] run data merge entity @s {Silent:1b}",
    "kill @e[type=!player]",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scattered_scenarios(
        (vanilla, None),
        (ours, None),
        "drowned",
        &[(OPERATOR, saved), (OPERATOR, drowning)],
    )
}

fn saved(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    commands::run(session, POOL);
    let summoned = synced_command(session, WET, SETTLE);
    commands::run(session, DRY);
    step_ticks_in_phase(session, summoned, SETTLE_TICKS);
    commands::run(session, HURTS);
    commands::run(session, KILLS);
    step_ticks_in_phase(session, summoned, DYING_TICKS);
    commands::run(session, RESAVE);
}

fn drowning(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    commands::run(session, POOL);
    let summoned = synced_command(session, ZOMBIE, SETTLE);
    commands::run(session, HUSK);
    step_ticks_in_phase(session, summoned, SOAK_TICKS);
    commands::run(session, SOON);
    step_ticks_in_phase(session, summoned, CONVERT_TICKS);
    commands::run(session, CONVERTED);
    session.transcript.hide_system_chat = true;
    commands::run(session, SILENCED);
    step_ticks_in_phase(session, summoned, DYING_TICKS);
    commands::run(session, RESAVE);
}
