use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play;

use super::commands::{self as console, step_ticks_in_phase, synced_command};
use super::dragon_limbs as limbs;
use super::interaction::{Sequence, select};
use super::join::Session;
use super::players::OPERATOR;
use super::portals;
use super::scenario::compare_scattered_scenarios;
use super::sight::punch;
use super::spawned::type_id;

pub const GROUP: &str = "dragons";

const SKY_DROPPED_ON_LOAD: (i32, i32) = (0, -1);

pub(super) const SETTLE: Duration = Duration::from_millis(1500);
const SWING: Duration = Duration::from_millis(1200);
const DRAGON: &str = "minecraft:ender_dragon";
const HEAD: i32 = 1;
const WING: i32 = 7;
const BLAST_TICKS: u64 = 2;
const ARROW_TICKS: u64 = 8;
const DRIFT_TICKS: u64 = 40;
const DEATH_TICKS: u64 = 205;
const CLEAR: &[&str] = &["kill @e[type=!player]", "tick unfreeze"];
pub(super) const HALL: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule mob_drops false",
    "gamemode creative @s",
    "difficulty normal",
    "clear @s",
    "tp @s 20.5 -60 0.5 -90 0",
    "tick freeze",
];
const BOSS: &str = r#"summon ender_dragon 40.5 -50 0.5 {NoAI:1b,Silent:1b,UUID:[I;7,24,1,1],Rotation:[0f,0f],Tags:["boss"]}"#;
const QUESTIONS: &[&str] = &[
    "data get entity @e[tag=boss,limit=1] Health",
    "data get entity @e[tag=boss,limit=1] DragonPhase",
    "data get entity @e[tag=boss,limit=1] DragonDeathTime",
    "attribute @e[tag=boss,limit=1] minecraft:max_health get",
    "effect give @e[tag=boss,limit=1] minecraft:speed 10",
    "damage @e[tag=boss,limit=1] 5 minecraft:generic",
    "damage @e[tag=boss,limit=1] 5 minecraft:on_fire",
    "damage @e[tag=boss,limit=1] 5 minecraft:fall",
    "data get entity @e[tag=boss,limit=1] Health",
    "damage @e[tag=boss,limit=1] 10 minecraft:explosion",
    "data get entity @e[tag=boss,limit=1] Health",
    "damage @e[tag=boss,limit=1] 10 minecraft:player_attack by @s",
    "damage @e[tag=boss,limit=1] 40 minecraft:player_attack by @s",
    "data get entity @e[tag=boss,limit=1] Health",
    "data merge entity @e[tag=boss,limit=1] {DragonPhase:0}",
    "data get entity @e[tag=boss,limit=1] DragonPhase",
    "data merge entity @e[tag=boss,limit=1] {Health:2f}",
    "damage @e[tag=boss,limit=1] 100 minecraft:explosion",
    "data get entity @e[tag=boss,limit=1] Health",
    "data get entity @e[tag=boss,limit=1] DragonPhase",
    "damage @e[tag=boss,limit=1] 100 minecraft:explosion",
    "kill @e[tag=boss]",
    "execute if entity @e[tag=boss]",
];
const TARGET: &str = r#"summon ender_dragon 40.5 -50 0.5 {NoAI:1b,Silent:1b,UUID:[I;7,24,2,1],Rotation:[0f,0f],Tags:["boss"]}"#;
const BLAST: &str = "summon tnt 0.5 0 0.5 {fuse:0,UUID:[I;7,24,2,2]}";
const SCARS: &[&str] = &[
    "data get entity @e[tag=boss,limit=1] Health",
    "data get entity @e[tag=boss,limit=1] DragonPhase",
];
const LEDGE: &[&str] = &[
    "setblock 0 -1 2 minecraft:stone",
    "tp @s 0.5 0 2.5 180 0",
    "gamemode survival @s",
];
const WOUNDS: &[&str] = &[
    "data get entity @e[tag=boss,limit=1] Health",
    "gamemode creative @s",
    "setblock 0 -1 2 minecraft:air",
];
const DART: &str = "summon arrow 0.5 1.5 -6 {Motion:[0d,0d,1d],NoGravity:1b,UUID:[I;7,24,3,2]}";
const DART_LOOKS: &[&str] = &[
    "data get entity @e[type=arrow,limit=1] Fire",
    "data get entity @e[type=arrow,limit=1] Motion",
    "data get entity @e[tag=boss,limit=1] Health",
];
const HOVERER: &str = r#"summon ender_dragon 60.5 -40 0.5 {Silent:1b,UUID:[I;7,24,4,1],Rotation:[0f,0f],Tags:["boss"]}"#;
const DRIFTED: &[&str] = &[
    "data get entity @e[tag=boss,limit=1] Pos",
    "data get entity @e[tag=boss,limit=1] Rotation",
    "data get entity @e[tag=boss,limit=1] Motion",
    "data get entity @e[tag=boss,limit=1] DragonPhase",
];
const DOOMED: &str = r#"summon ender_dragon 40.5 -50 0.5 {NoAI:1b,Silent:1b,Health:1f,UUID:[I;7,24,5,1],Rotation:[0f,0f],Tags:["boss"]}"#;
const DOOM: &[&str] = &[
    "damage @e[tag=boss,limit=1] 5 minecraft:explosion",
    "data merge entity @e[tag=boss,limit=1] {Silent:0b}",
];
const DEATH_LOOKS: &[&str] = &[
    "data get entity @e[tag=boss,limit=1] DragonDeathTime",
    "data get entity @e[tag=boss,limit=1] Pos",
];
const GONE: &[&str] = &["execute if entity @e[tag=boss]"];
const LIMBED: &str = r#"summon ender_dragon 40.5 -50 0.5 {NoAI:1b,Silent:1b,UUID:[I;7,24,7,1],Rotation:[0f,0f],Tags:["boss"]}"#;
pub(super) const LIMB_TICKS: u64 = 2;
const LIMBS: &[&str] = &[
    "execute if entity @e[type=minecraft:ender_dragon]",
    "execute if entity @e[type=minecraft:ender_dragon,distance=..70]",
    "execute if entity @e[tag=boss,distance=..70]",
    "execute if entity @e[type=minecraft:ender_dragon,dx=30,dy=30,dz=30]",
    "tag @e[type=minecraft:ender_dragon,distance=..70,tag=!boss] add limb",
    "execute if entity @e[tag=limb]",
    "execute if entity @e[tag=limb,distance=..70]",
    "data get entity @e[tag=limb,distance=..70,limit=1] Pos",
    "data get entity @e[tag=limb,distance=..70,limit=1] Tags",
    "data get entity @e[tag=limb,distance=..70,limit=1] Fire",
    "data get entity @e[tag=limb,distance=..70,limit=1] Air",
    "data get entity @e[tag=limb,distance=..70,limit=1,sort=furthest] Pos",
    "damage @e[tag=limb,distance=..70,limit=1] 8 minecraft:player_attack by @s",
    "data get entity @e[tag=boss,limit=1] Health",
    "damage @e[tag=limb,distance=..70,limit=1,sort=furthest] 8 minecraft:player_attack by @s",
    "data get entity @e[tag=boss,limit=1] Health",
    "damage @e[tag=limb,distance=..70,limit=1] 8 minecraft:on_fire",
    "tp @e[tag=limb,distance=..70,limit=1] 30 -50 0.5",
    "data get entity @e[tag=limb,distance=..70,limit=1] Pos",
    "data merge entity @e[tag=limb,distance=..70,limit=1] {Pos:[32d,-50d,0.5d],Invulnerable:1b}",
    "data get entity @e[tag=limb,distance=..70,limit=1] Pos",
    "damage @e[tag=limb,distance=..70,limit=1] 8 minecraft:player_attack by @s",
    "team add wings",
    "team join wings @e[tag=limb,distance=..70]",
    "execute if entity @e[team=wings,distance=..70]",
    "kill @e[tag=limb,distance=..70,limit=1]",
    "execute if entity @e[tag=limb,distance=..70]",
    "tag @e[tag=limb,distance=..70] remove limb",
    "execute if entity @e[team=wings,distance=..70]",
];
const LIMB_AWAY: &[&str] = &[
    "execute in minecraft:the_nether run forceload add 0 0",
    "tag @e[team=wings,distance=..70,limit=1] add traveller",
    "execute as @e[tag=traveller,distance=..70,limit=1] in minecraft:the_nether run tp @s 8.5 100 8.5 90 0",
    "execute if entity @e[tag=traveller,distance=..70]",
    "execute if entity @e[team=wings,distance=..70]",
    "execute in minecraft:the_nether if entity @e[type=minecraft:ender_dragon,x=8,y=100,z=8,distance=..10]",
    "execute in minecraft:the_nether run data get entity @e[tag=traveller,x=8,y=100,z=8,distance=..10,limit=1] Pos",
    "execute in minecraft:the_nether run data get entity @e[tag=traveller,x=8,y=100,z=8,distance=..10,limit=1] Rotation",
    "execute in minecraft:the_nether run data get entity @e[tag=traveller,x=8,y=100,z=8,distance=..10,limit=1] Health",
    "execute in minecraft:the_nether run data get entity @e[tag=traveller,x=8,y=100,z=8,distance=..10,limit=1] DragonPhase",
    "execute in minecraft:the_nether run data get entity @e[tag=traveller,x=8,y=100,z=8,distance=..10,limit=1] Tags",
    "execute in minecraft:the_nether run kill @e[type=minecraft:ender_dragon,x=8,y=100,z=8,distance=..10]",
    "execute in minecraft:the_nether if entity @e[type=minecraft:ender_dragon,x=8,y=100,z=8,distance=..10]",
    "execute in minecraft:the_nether run forceload remove 0 0",
];
const LIMBS_MOVED: &[&str] = &[
    "execute if entity @e[type=minecraft:ender_dragon,distance=..70]",
    "damage @e[team=wings,distance=..70,limit=1,sort=furthest] 8 minecraft:player_attack by @s",
    "data get entity @e[tag=boss,limit=1] Health",
    "team remove wings",
];
pub const SETUP: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule fire_spread_radius_around_player 0",
    "execute in minecraft:the_end run forceload add -144 -144 159 -1",
    "execute in minecraft:the_end run forceload add -144 0 159 159",
];
const PODIUM_GROUND: &[&str] = &[
    "gamerule mob_drops false",
    "gamerule block_drops false",
    "gamerule mob_griefing false",
    "gamemode creative @s",
    "difficulty normal",
    "clear @s",
    "execute in minecraft:the_end run fill -8 40 -8 8 100 8 minecraft:air",
    "execute in minecraft:the_end run fill -8 30 -8 8 39 8 minecraft:end_stone",
    "execute in minecraft:the_end run setblock 3 39 0 minecraft:bedrock",
    "execute in minecraft:the_end run tp @s 3.5 40 4.5 180 45",
];
const ARRIVED: Duration = Duration::from_millis(3000);
const FROZEN: &[&str] = &["tick freeze", "give @s minecraft:end_crystal"];
const RESPAWN_CRYSTALS: [&str; 3] = [
    "execute in minecraft:the_end run summon end_crystal -2.5 40 0.5 {ShowBottom:0b,UUID:[I;7,24,6,1]}",
    "execute in minecraft:the_end run summon end_crystal 0.5 40 3.5 {ShowBottom:0b,UUID:[I;7,24,6,2]}",
    "execute in minecraft:the_end run summon end_crystal 0.5 40 -2.5 {ShowBottom:0b,UUID:[I;7,24,6,3]}",
];
const LAST_CRYSTAL_ON: [i32; 3] = [3, 39, 0];
const CRYSTAL_SLOT: i16 = 0;
const RESPAWN_TICKS: u64 = 151;
const RESPAWN_STEPS: usize = 4;
const EMBER_TICKS: u64 = 45;
const BAR_TICKS: u64 = 2;
const AFTERMATH_TICKS: u64 = 3;
const HORDE: &[&str] = &[
    "team add horde",
    "team modify horde color dark_purple",
    "team join horde @e[type=minecraft:ender_dragon]",
    "data merge entity @e[type=minecraft:ender_dragon,limit=1] {CustomName:\"Smaug\"}",
];
const NAMED_TICKS: u64 = 1;
const SLAY: &[&str] = &["kill @e[type=minecraft:ender_dragon]", "team remove horde"];
const PORTAL_LOOKS: &[&str] = &[
    "execute in minecraft:the_end if block 0 39 0 minecraft:bedrock",
    "execute in minecraft:the_end if block 0 42 0 minecraft:bedrock",
    "execute in minecraft:the_end if block 1 39 0 minecraft:end_portal",
    "execute in minecraft:the_end if block 0 40 1 minecraft:wall_torch",
    "execute in minecraft:the_end if entity @e[type=minecraft:end_crystal,distance=..8]",
    "execute in minecraft:the_end if block 0 40 0 minecraft:dragon_egg",
];
const GATEWAY_GONE: &[&str] = &[
    "execute in minecraft:the_end if block -92 75 -30 minecraft:end_gateway",
    "execute in minecraft:the_end run setblock -92 75 -30 minecraft:air",
];
const EMBERS: &[&str] = &[
    "execute at @e[type=minecraft:end_crystal] run summon minecraft:marker ~ ~ ~ {Tags:[\"ember\"]}",
    "execute at @e[type=minecraft:end_crystal] run setblock ~ ~ ~ minecraft:air",
    "kill @e[type=minecraft:end_crystal]",
];
const COLD: &[&str] = &[
    "execute at @e[tag=ember] run setblock ~ ~ ~ minecraft:stone",
    "execute at @e[tag=ember] run setblock ~ ~ ~ minecraft:air",
    "kill @e[tag=ember]",
    "execute in minecraft:the_end run setblock 3 40 0 minecraft:stone",
    "execute in minecraft:the_end run setblock 3 40 0 minecraft:air",
    "execute in minecraft:the_end run setblock -3 40 0 minecraft:stone",
    "execute in minecraft:the_end run setblock -3 40 0 minecraft:air",
    "execute in minecraft:the_end run setblock 0 40 -3 minecraft:stone",
    "execute in minecraft:the_end run setblock 0 40 -3 minecraft:air",
    "gamerule block_drops true",
];

pub fn unsettled_light(dimension: &str, x: i32, z: i32) -> bool {
    portals::unsettled_end_light(dimension, x, z)
        || (dimension.ends_with("the_end") && (x, z) == SKY_DROPPED_ON_LOAD)
}

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scattered_scenarios(
        (vanilla, None),
        (ours, None),
        GROUP,
        &[
            (OPERATOR, fields),
            (OPERATOR, parts),
            (OPERATOR, limbs),
            (OPERATOR, limbs::seats),
            (OPERATOR, limbs::watched),
            (OPERATOR, limbs::strays),
            (OPERATOR, limbs::triggers),
            (OPERATOR, limbs::blocked),
            (OPERATOR, melee),
            (OPERATOR, drift),
            (OPERATOR, dying),
            (OPERATOR, respawn),
        ],
    )
}

fn dragon_id(session: &Session) -> i32 {
    let dragon = type_id(DRAGON);
    session
        .transcript
        .spawned
        .iter()
        .rev()
        .find(|(_, kind)| *kind == dragon)
        .map(|(id, _)| *id)
        .expect("the dragon was spawned")
}

pub(super) fn finish(session: &mut Session) {
    console::run(session, CLEAR);
}

fn fields(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    console::run(session, HALL);
    synced_command(session, BOSS, SETTLE);
    console::run(session, QUESTIONS);
    finish(session);
}

fn parts(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    console::run(session, HALL);
    let summoned = synced_command(session, TARGET, SETTLE);
    synced_command(session, BLAST, SETTLE);
    step_ticks_in_phase(session, summoned, BLAST_TICKS);
    console::run(session, SCARS);
    finish(session);
}

fn limbs(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    session.transcript.mask_team_members = true;
    console::run(session, HALL);
    let summoned = synced_command(session, LIMBED, SETTLE);
    step_ticks_in_phase(session, summoned, LIMB_TICKS);
    console::run(session, LIMBS);
    step_ticks_in_phase(session, summoned, 1);
    console::run(session, LIMB_AWAY);
    console::run(session, LIMBS_MOVED);
    finish(session);
}

fn melee(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    console::run(session, HALL);
    let summoned = synced_command(session, TARGET, SETTLE);
    let dragon = dragon_id(session);
    console::run(session, LEDGE);
    session.step(
        "punches the dragon's head",
        &[play::attack(dragon + HEAD), punch()],
        SWING,
    );
    session.step(
        "punches its wing",
        &[play::attack(dragon + WING), punch()],
        SWING,
    );
    console::run(session, WOUNDS);
    synced_command(session, DART, SETTLE);
    step_ticks_in_phase(session, summoned, ARROW_TICKS);
    console::run(session, DART_LOOKS);
    finish(session);
}

fn drift(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    console::run(session, HALL);
    let summoned = synced_command(session, HOVERER, SETTLE);
    step_ticks_in_phase(session, summoned, DRIFT_TICKS);
    console::run(session, DRIFTED);
    finish(session);
}

fn dying(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    console::run(session, HALL);
    let summoned = synced_command(session, DOOMED, SETTLE);
    console::run(session, DOOM);
    step_ticks_in_phase(session, summoned, 1);
    console::run(session, DEATH_LOOKS);
    step_ticks_in_phase(session, summoned, DEATH_TICKS);
    console::run(session, GONE);
    finish(session);
}

fn respawn(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    session.transcript.mask_hatched = true;
    session.transcript.mask_team_members = true;
    session.transcript.hidden_mover_kinds.push(type_id(DRAGON));
    console::run(session, PODIUM_GROUND);
    session.step("arrives in the End", &[], ARRIVED);
    console::run(session, FROZEN);
    let summoned = synced_command(session, RESPAWN_CRYSTALS[0], SETTLE);
    for crystal in &RESPAWN_CRYSTALS[1..] {
        synced_command(session, crystal, SETTLE);
    }
    let hand = Sequence::default();
    session.step(
        "sets the last crystal on the exit portal",
        &[select(CRYSTAL_SLOT), hand.place_on_top(LAST_CRYSTAL_ON)],
        SETTLE,
    );
    for _ in 0..RESPAWN_STEPS {
        step_ticks_in_phase(session, summoned, RESPAWN_TICKS);
    }
    step_ticks_in_phase(session, summoned, BAR_TICKS);
    console::run(session, HORDE);
    step_ticks_in_phase(session, summoned, NAMED_TICKS);
    console::run(session, SLAY);
    step_ticks_in_phase(session, summoned, AFTERMATH_TICKS);
    console::run(session, PORTAL_LOOKS);
    console::run(session, GATEWAY_GONE);
    console::run(session, EMBERS);
    step_ticks_in_phase(session, summoned, EMBER_TICKS);
    console::run(session, COLD);
    finish(session);
}
