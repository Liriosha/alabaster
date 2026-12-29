use std::net::SocketAddr;
use std::time::Duration;

use super::combat;
use super::commands::{self, step_ticks_in_phase, synced_command};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scattered_scenarios;

pub const GROUP: &str = "attack-goals";
const SETTLE: Duration = Duration::from_millis(1500);

const FIELD: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule mob_drops false",
    "gamerule natural_health_regeneration false",
    "difficulty normal",
    "gamerule advance_time false",
    "time set midnight",
    "gamemode creative",
    "setblock 20 -60 0 minecraft:scaffolding[distance=0,bottom=false]",
    "tp @s 20.5 -60 -0.4 0 0",
    "tick freeze",
];
const STILL: &str = r#"summon zombie 20.5 -60 0.5 {UUID:[I;7,7,15,1],IsBaby:1b,OnGround:1b,Silent:1b,PersistenceRequired:1b,Rotation:[180f,0f],Tags:["still"],last_hurt_by_mob:[I;-982590778,288635462,-1486187044,-1744291595],ticks_since_last_hurt_by_mob:1,attributes:[{id:"minecraft:movement_speed",base:0.0d},{id:"minecraft:attack_damage",base:1.0d},{id:"minecraft:knockback_resistance",base:1.0d}]}"#;
const FIGHT_TICKS: u64 = 60;
const FORGIVEN_TICKS: u64 = 45;
const STRUCK: &[&str] = &["data get entity @s Health"];
const FOUND: &[&str] = &["data get entity @e[tag=still,limit=1] Pos"];
const CALM: &[&str] = &[
    "gamemode creative",
    "effect give @s minecraft:instant_health 1 5 true",
    "kill @e[tag=still]",
];
const DYING_TICKS: u64 = 25;
const CREDITED: &[&str] = &[
    "tick freeze",
    "scoreboard objectives add kills totalKillCount",
    "scoreboard objectives add slain minecraft.custom:minecraft.mob_kills",
    "advancement revoke @s only minecraft:adventure/kill_a_mob",
    r#"summon zombie 24.5 -60 0.5 {NoAI:1b,Silent:1b,PersistenceRequired:1b,CustomName:"Wilbur",Tags:["credited"],last_hurt_by_mob:[I;-982590778,288635462,-1486187044,-1744291595],ticks_since_last_hurt_by_mob:1}"#,
    "kill @e[tag=credited]",
    "scoreboard players get @s kills",
    "scoreboard players get @s slain",
    "tick unfreeze",
];

const VEILED: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule mob_drops false",
    "difficulty normal",
    "gamerule advance_time false",
    "time set midnight",
    "tp @s 40.5 -60 0.5 0 0",
    "gamemode survival",
    "item replace entity @s armor.head with minecraft:skeleton_skull",
    "tick freeze",
];
const WATCHER: &str = r#"summon skeleton 40.5 -60 12.5 {UUID:[I;7,7,15,4],Silent:1b,PersistenceRequired:1b,Rotation:[180f,0f],Tags:["watcher"],attributes:[{id:"minecraft:movement_speed",base:0.0d}]}"#;
const WATCH_TICKS: u64 = 100;
const SPOTTED: &[&str] = &["execute as @e[tag=watcher] on target run say spotted"];
const UNVEIL: &[&str] = &[
    "gamemode creative",
    "item replace entity @s armor.head with minecraft:air",
    "kill @e[tag=watcher]",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scattered_scenarios(
        (vanilla, None),
        (ours, None),
        GROUP,
        &[(OPERATOR, attack), (OPERATOR, credited), (OPERATOR, veiled)],
    )
}

fn attack(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    commands::run(session, FIELD);
    commands::run(session, &["gamemode survival"]);
    let summoned = synced_command(session, STILL, SETTLE);
    step_ticks_in_phase(session, summoned, FIGHT_TICKS);
    commands::run(session, FOUND);
    commands::run(session, STRUCK);
    step_ticks_in_phase(session, summoned, FORGIVEN_TICKS);
    session.transcript.hide_system_chat = true;
    commands::run(session, CALM);
    step_ticks_in_phase(session, summoned, DYING_TICKS);
    combat::forgotten(session);
    commands::run(session, &["tick unfreeze"]);
}

fn veiled(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    commands::run(session, VEILED);
    let summoned = synced_command(session, WATCHER, SETTLE);
    step_ticks_in_phase(session, summoned, WATCH_TICKS);
    commands::run(session, SPOTTED);
    session.transcript.hide_system_chat = true;
    commands::run(session, UNVEIL);
    step_ticks_in_phase(session, summoned, DYING_TICKS);
    commands::run(session, &["tick unfreeze"]);
}

fn credited(session: &mut Session) {
    commands::run(session, CREDITED);
    session.listen("Wilbur's body fades", SETTLE);
}
