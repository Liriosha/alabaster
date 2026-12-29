use std::net::SocketAddr;
use std::time::Duration;

use calcite_nbt::{Accounter, read_any_prefix};

use super::commands::{self as console, step_ticks_in_phase, synced_command};
use super::interaction::{Sequence, select};
use super::join::Session;
use super::mobs::use_on;
use super::normalize::hex;
use super::players::OPERATOR;
use super::scenario::compare_scattered_scenarios;
use super::spawned::last_spawned;
use super::summon::masked_entity_title;

pub const GROUP: &str = "withers";

const SETTLE: Duration = Duration::from_millis(1500);
const WITHER: &str = "minecraft:wither";
const ADD_BAR: u8 = 0;
const RENAME_BAR: u8 = 3;
const DYING_TICKS: u64 = 25;
const FLIGHT_TICKS: u64 = 8;
const POISON_TICKS: u64 = 30;
const DISPENSE_TICKS: u64 = 4;
const CHARGE_TICKS: u64 = 200;
const REMAINING_CHARGE_TICKS: u64 = 19;
const SKULL_SLOT: i16 = 0;
const CLEAR: &[&str] = &["kill @e[type=!player]"];
const LEFTOVERS: &[&str] = &["kill @e[type=item]"];
const THAW: &[&str] = &["tick unfreeze"];
const RESAVE: &[&str] = &[
    "setblock 24 -64 -8 minecraft:obsidian",
    "setblock 24 -64 -8 minecraft:bedrock",
    "setblock 24 -64 8 minecraft:obsidian",
    "setblock 24 -64 8 minecraft:bedrock",
    "setblock 40 -64 -8 minecraft:obsidian",
    "setblock 40 -64 -8 minecraft:bedrock",
    "setblock 40 -64 8 minecraft:obsidian",
    "setblock 40 -64 8 minecraft:bedrock",
];
const HALL: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule mob_drops true",
    "gamemode creative",
    "difficulty normal",
    "tp @s 20.5 -60 0.5 -90 0",
    "tick freeze",
];
const BOSS: &str = r#"summon wither 28.5 -60 0.5 {NoAI:1b,Silent:1b,UUID:[I;7,23,1,1],CustomName:"Bossy",Rotation:[0f,0f],Tags:["boss"]}"#;
const COMPANY: &[&str] = &[
    "summon wither_skeleton 28.5 -60 4.5 {NoAI:1b,Silent:1b,UUID:[I;7,23,1,2],Tags:[\"friend\"]}",
    "summon pig 28.5 -60 -3.5 {NoAI:1b,Silent:1b,UUID:[I;7,23,1,3],Tags:[\"foe\"]}",
];
const QUESTIONS: &[&str] = &[
    "data get entity @e[tag=boss,limit=1] Health",
    "data get entity @e[tag=boss,limit=1] Invul",
    "attribute @e[tag=boss,limit=1] minecraft:max_health get",
    "attribute @e[tag=boss,limit=1] minecraft:armor get",
    "attribute @e[tag=boss,limit=1] minecraft:movement_speed get",
    "attribute @e[tag=boss,limit=1] minecraft:flying_speed get",
    "attribute @e[tag=boss,limit=1] minecraft:follow_range get",
    "effect give @e[tag=boss,limit=1] minecraft:wither 10",
    "effect give @e[tag=boss,limit=1] minecraft:speed 10",
    "summon arrow 26.5 -57 0.5 {NoGravity:1b,UUID:[I;7,23,1,4],Tags:[\"dart\"]}",
    "damage @e[tag=boss,limit=1] 5 minecraft:drown",
    "damage @e[tag=boss,limit=1] 5 minecraft:generic",
    "damage @e[tag=boss,limit=1] 8 minecraft:mob_attack by @e[tag=friend,limit=1]",
    "damage @e[tag=boss,limit=1] 10 minecraft:mob_attack by @e[tag=foe,limit=1]",
    "data merge entity @e[tag=boss,limit=1] {Health:100f}",
    "damage @e[tag=boss,limit=1] 20 minecraft:arrow by @e[tag=dart,limit=1]",
    "damage @e[tag=boss,limit=1] 20 minecraft:arrow by @e[tag=dart,limit=1] from @e[tag=foe,limit=1]",
    "data merge entity @e[tag=boss,limit=1] {Health:200f}",
    "damage @e[tag=boss,limit=1] 20 minecraft:arrow by @e[tag=dart,limit=1]",
    "data merge entity @e[tag=boss,limit=1] {Invul:100}",
    "damage @e[tag=boss,limit=1] 30 minecraft:generic",
    "damage @e[tag=boss,limit=1] 40 minecraft:out_of_world",
    "data get entity @e[tag=boss,limit=1] Health",
    "data get entity @e[tag=boss,limit=1] Invul",
    "data merge entity @e[tag=boss,limit=1] {CustomName:\"Renamed\"}",
    "data merge entity @e[tag=boss,limit=1] {CustomName:\"Renamed\"}",
];
const SLAIN: &[&str] = &["kill @e[tag=boss]"];
const STAR: &[&str] = &[
    "data get entity @e[type=item,limit=1] Age",
    "data get entity @e[type=item,limit=1] Item",
    "kill @e[type=item]",
    "gamerule mob_drops false",
];
const GARDEN: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule mob_drops false",
    "gamerule mob_griefing true",
    "gamemode creative",
    "difficulty normal",
    "tp @s 20.5 -60 0.5 -90 0",
    "tick freeze",
    "setblock 30 -61 0 minecraft:stone",
];
const GARDENER: &str = "summon wither 30.5 -60 5.5 {NoAI:1b,Silent:1b,UUID:[I;7,23,2,1],Rotation:[0f,0f],Tags:[\"boss\"]}";
const VICTIMS: &[&str] = &[
    "summon chicken 26.5 -60 0.5 {NoAI:1b,Silent:1b,UUID:[I;7,23,2,2],Tags:[\"first\"]}",
    "summon chicken 28.5 -60 0.5 {NoAI:1b,Silent:1b,UUID:[I;7,23,2,3],Tags:[\"second\"]}",
    "summon chicken 30.5 -60 0.5 {NoAI:1b,Silent:1b,UUID:[I;7,23,2,4],Tags:[\"third\"]}",
    "damage @e[tag=first,limit=1] 100 minecraft:mob_attack by @e[tag=boss,limit=1]",
    "execute if block 26 -60 0 minecraft:wither_rose",
    "damage @e[tag=third,limit=1] 100 minecraft:mob_attack by @e[tag=boss,limit=1]",
    "execute if block 30 -60 0 minecraft:air",
    "gamerule mob_griefing false",
    "damage @e[tag=second,limit=1] 100 minecraft:mob_attack by @e[tag=boss,limit=1]",
    "execute if block 28 -60 0 minecraft:air",
    "gamerule mob_griefing true",
];
const BLOOMS: &[&str] = &[
    "execute if entity @e[type=item,nbt={Item:{id:\"minecraft:wither_rose\"}}]",
    "kill @e[type=item]",
    "setblock 26 -60 0 minecraft:air",
    "setblock 30 -61 0 minecraft:grass_block",
];
const RANGE: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule mob_drops false",
    "gamerule block_drops false",
    "gamerule mob_griefing true",
    "gamemode creative",
    "difficulty normal",
    "tp @s 20.5 -60 0.5 -90 0",
    "tick freeze",
    "setblock 30 -55 -4 minecraft:obsidian",
    "setblock 30 -55 0 minecraft:obsidian",
    "setblock 30 -55 4 minecraft:bedrock",
];
const SKULLS: &[&str] = &[
    "summon wither_skull 29.6 -54.65 -3.5 {dangerous:1b,Motion:[0.5d,0d,0d],acceleration_power:0d,UUID:[I;7,23,3,1]}",
    "summon wither_skull 29.6 -54.65 0.5 {Motion:[0.5d,0d,0d],acceleration_power:0d,UUID:[I;7,23,3,2]}",
    "summon wither_skull 29.6 -54.65 4.5 {dangerous:1b,Motion:[0.5d,0d,0d],acceleration_power:0d,UUID:[I;7,23,3,3]}",
];
const SKULL_LOOKS: &[&str] = &[
    "data get entity @e[type=wither_skull,limit=1,sort=nearest] dangerous",
    "data get entity @e[type=wither_skull,limit=1,sort=furthest] dangerous",
];
const CRATERS: &[&str] = &[
    "execute if block 30 -55 -4 minecraft:air",
    "execute if block 30 -55 0 minecraft:obsidian",
    "execute if block 30 -55 4 minecraft:bedrock",
    "gamerule block_drops true",
    "fill 30 -55 -4 30 -55 4 minecraft:air",
];
const PEN: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule mob_drops false",
    "gamerule mob_griefing true",
    "gamemode creative",
    "difficulty normal",
    "tp @s 20.5 -60 0.5 -90 0",
    "tick freeze",
    "fill 24 -56 -6 34 -56 7 minecraft:obsidian",
];
const KEEPER: &str = "summon wither 25.5 -55 6.5 {NoAI:1b,Silent:1b,UUID:[I;7,23,4,1],Health:200f,Rotation:[0f,0f],Tags:[\"boss\"]}";
const PIGS: &[&str] = &[
    r#"summon pig 30.5 -55 -4.5 {NoAI:1b,Silent:1b,UUID:[I;7,23,4,2],Health:100f,Tags:["stray"],attributes:[{id:"minecraft:max_health",base:100.0d},{id:"minecraft:knockback_resistance",base:1.0d},{id:"minecraft:explosion_knockback_resistance",base:1.0d}]}"#,
    r#"summon pig 30.5 -55 0.5 {NoAI:1b,Silent:1b,UUID:[I;7,23,4,3],Health:1f,Tags:["prey"],attributes:[{id:"minecraft:knockback_resistance",base:1.0d},{id:"minecraft:explosion_knockback_resistance",base:1.0d}]}"#,
    r#"summon pig 30.5 -55 3.5 {NoAI:1b,Silent:1b,UUID:[I;7,23,4,4],Health:100f,Tags:["hardy"],attributes:[{id:"minecraft:max_health",base:100.0d},{id:"minecraft:knockback_resistance",base:1.0d},{id:"minecraft:explosion_knockback_resistance",base:1.0d}]}"#,
];
const BITES: &[&str] = &[
    "summon wither_skull 29.5 -54.5 -4.5 {Motion:[0.5d,0d,0d],acceleration_power:0d,UUID:[I;7,23,4,5]}",
    "summon wither_skull 29.5 -54.5 0.5 {Motion:[0.5d,0d,0d],acceleration_power:0d,UUID:[I;7,23,4,6],Owner:[I;7,23,4,1]}",
];
const HARD: &str = "difficulty hard";
const HARD_BITE: &[&str] = &[
    "summon wither_skull 29.5 -54.5 3.5 {Motion:[0.5d,0d,0d],acceleration_power:0d,UUID:[I;7,23,4,7],Owner:[I;7,23,4,1]}",
];
const WOUNDS: &[&str] = &[
    "data get entity @e[tag=stray,limit=1] Health",
    "data get entity @e[tag=stray,limit=1] active_effects",
    "data get entity @e[tag=hardy,limit=1] Health",
    "data get entity @e[tag=hardy,limit=1] active_effects",
    "data get entity @e[tag=boss,limit=1] Health",
    "execute if entity @e[tag=prey]",
    "execute if entity @e[type=item]",
    "difficulty normal",
    "fill 24 -56 -6 34 -56 7 minecraft:air",
];
const ALTAR: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule mob_drops false",
    "gamemode creative",
    "difficulty normal",
    "tp @s 22.5 -60 0.5 -90 0",
    "tick freeze",
    "clear @s",
    "give @s minecraft:wither_skeleton_skull",
    "setblock 26 -60 0 minecraft:soul_sand",
    "fill 25 -59 0 27 -59 0 minecraft:soul_sand",
    "setblock 25 -58 0 minecraft:wither_skeleton_skull",
];
const LAST_SKULL: &str = "setblock 27 -58 0 minecraft:wither_skeleton_skull";
const SUMMIT: [i32; 3] = [26, -59, 0];
const RISEN: &[&str] = &[
    "execute positioned 26.5 -59.45 0.5 if entity @e[type=wither,distance=..0.001]",
    "data get entity @e[type=wither,limit=1] Invul",
    "data get entity @e[type=wither,limit=1] Health",
    "data get entity @e[type=wither,limit=1] Rotation",
    "execute if block 26 -59 0 minecraft:air",
    "execute if block 26 -58 0 minecraft:air",
    "clear @s",
    "kill @e[type=wither]",
];
const SHRINE: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule mob_drops false",
    "gamerule mob_griefing false",
    "gamemode creative",
    "difficulty easy",
    "tp @s 8.5 -60 0.5 -90 0",
    "tick freeze",
    "setblock 26 -60 0 minecraft:soul_sand",
    "fill 25 -59 0 27 -59 0 minecraft:soul_sand",
    "setblock 25 -58 0 minecraft:wither_skeleton_skull",
    "setblock 27 -58 0 minecraft:wither_skeleton_skull",
    "setblock 26 -58 -1 minecraft:dispenser[facing=south]{Items:[{Slot:0b,id:\"minecraft:wither_skeleton_skull\",count:1}]}",
];
const TRIGGER: &str = "setblock 26 -58 -2 minecraft:redstone_block";
const CHARGING: &[&str] = &[
    "execute if entity @e[type=wither]",
    "data get entity @e[type=wither,limit=1] Invul",
    "data get entity @e[type=wither,limit=1] Health",
];
const UNLEASHED: &[&str] = &[
    "data get entity @e[type=wither,limit=1] Invul",
    "data get entity @e[type=wither,limit=1] Health",
    "kill @e[type=wither]",
];
const SHRINE_CLEAR: &[&str] = &[
    "gamerule mob_griefing true",
    "difficulty normal",
    "fill 26 -58 -2 26 -58 -1 minecraft:air",
];
const TEAM: &[&str] = &[
    "team add crimson",
    "team modify crimson color red",
    r#"team modify crimson prefix "<""#,
    r#"team modify crimson suffix ">""#,
    "team join crimson 00000007-0000-0017-0000-000700000001",
    r#"give @s minecraft:name_tag[custom_name="Tagged"]"#,
];
const TEAMED: &str = r#"summon wither 24.5 -60 0.5 {NoAI:1b,Silent:1b,UUID:[I;7,23,7,1],CustomName:"Reddy",Rotation:[0f,0f],Tags:["boss"]}"#;
const RETITLED: &[&str] = &[
    "data merge entity @e[tag=boss,limit=1] {CustomName:\"Ruby\"}",
    "team leave 00000007-0000-0017-0000-000700000001",
    "data merge entity @e[tag=boss,limit=1] {Health:200f}",
    "data merge entity @e[tag=boss,limit=1] {CustomName:\"Plain\"}",
    "team join crimson 00000007-0000-0017-0000-000700000001",
];
const DISBANDED: &[&str] = &[
    "data get entity @e[tag=boss,limit=1] CustomName",
    "team remove crimson",
    "clear @s",
];
const TEAM_TICKS: u64 = 2;
const HEIGHTS: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule mob_drops false",
    "gamerule block_drops false",
    "gamerule mob_griefing true",
    "gamemode creative",
    "difficulty easy",
    "tp @s 8.5 -60 0.5 -90 0",
    "tick freeze",
    "setblock 26 -21 0 minecraft:stone",
    "setblock 26 0 0 minecraft:stone",
];
const LIT_RING: &[&str] = &[
    "setblock 8 -64 -8 minecraft:obsidian",
    "setblock 8 -64 -8 minecraft:bedrock",
    "setblock 8 -64 8 minecraft:obsidian",
    "setblock 8 -64 8 minecraft:bedrock",
    "setblock 8 -64 24 minecraft:obsidian",
    "setblock 8 -64 24 minecraft:bedrock",
    "setblock 24 -64 24 minecraft:obsidian",
    "setblock 24 -64 24 minecraft:bedrock",
    "setblock 40 -64 24 minecraft:obsidian",
    "setblock 40 -64 24 minecraft:bedrock",
];
const GIANT: &str = r#"summon wither 26.5 -30 0.5 {Silent:1b,Invul:3,UUID:[I;7,23,8,1],Rotation:[0f,0f],attributes:[{id:"minecraft:scale",base:2.0d}]}"#;
const BLAST_TICKS: u64 = 3;
const CRATER: &[&str] = &[
    "data get entity @e[type=wither,limit=1] Invul",
    "attribute @e[type=wither,limit=1] minecraft:scale get",
    "execute if block 26 -21 0 minecraft:air",
    "execute if block 26 0 0 minecraft:stone",
    "kill @e[type=wither]",
    "gamerule block_drops true",
    "fill 26 -21 0 26 0 0 minecraft:air",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scattered_scenarios(
        (vanilla, None),
        (ours, None),
        GROUP,
        &[
            (OPERATOR, boss),
            (OPERATOR, roses),
            (OPERATOR, skulls),
            (OPERATOR, bites),
            (OPERATOR, placed),
            (OPERATOR, dispensed),
            (OPERATOR, teamed),
            (OPERATOR, scaled),
        ],
    )
}

pub fn masked_boss_bar(rest: &[u8]) -> Option<String> {
    let (&operation, body) = rest.split_first()?;
    if operation != ADD_BAR && operation != RENAME_BAR {
        return None;
    }
    let (_, used) = read_any_prefix(body, &mut Accounter::unlimited()).ok()?;
    let title = masked_entity_title(&body[..used])?;
    Some(format!(
        "boss_event {operation} entity uuid masked {title} {}",
        hex(&body[used..])
    ))
}

fn summon_all(session: &mut Session, summons: &[&str]) {
    for summon in summons {
        synced_command(session, summon, SETTLE);
    }
}

fn finish(session: &mut Session, summoned: u64) {
    console::run(session, CLEAR);
    step_ticks_in_phase(session, summoned, DYING_TICKS);
    console::run(session, LEFTOVERS);
    console::run(session, RESAVE);
    console::run(session, THAW);
}

fn boss(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    console::run(session, HALL);
    let summoned = synced_command(session, BOSS, SETTLE);
    summon_all(session, COMPANY);
    console::run(session, QUESTIONS);
    console::run(session, SLAIN);
    step_ticks_in_phase(session, summoned, DYING_TICKS);
    console::run(session, STAR);
    finish(session, summoned);
}

fn roses(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    console::run(session, GARDEN);
    let summoned = synced_command(session, GARDENER, SETTLE);
    summon_all(session, &VICTIMS[..3]);
    console::run(session, &VICTIMS[3..]);
    step_ticks_in_phase(session, summoned, DYING_TICKS);
    console::run(session, BLOOMS);
    finish(session, summoned);
}

fn skulls(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    console::run(session, RANGE);
    let summoned = synced_command(session, SKULLS[0], SETTLE);
    summon_all(session, &SKULLS[1..]);
    console::run(session, SKULL_LOOKS);
    step_ticks_in_phase(session, summoned, FLIGHT_TICKS);
    console::run(session, CRATERS);
    finish(session, summoned);
}

fn bites(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    console::run(session, PEN);
    let summoned = synced_command(session, KEEPER, SETTLE);
    summon_all(session, PIGS);
    summon_all(session, BITES);
    step_ticks_in_phase(session, summoned, FLIGHT_TICKS);
    console::run(session, &[HARD]);
    summon_all(session, HARD_BITE);
    step_ticks_in_phase(session, summoned, POISON_TICKS);
    console::run(session, WOUNDS);
    finish(session, summoned);
}

fn placed(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    console::run(session, ALTAR);
    let summoned = synced_command(session, LAST_SKULL, SETTLE);
    let hand = Sequence::default();
    session.step("selects the skull", &[select(SKULL_SLOT)], SETTLE);
    session.step(
        "tops the altar with a skull",
        &[hand.place_on_top(SUMMIT)],
        SETTLE,
    );
    console::run(session, RISEN);
    finish(session, summoned);
}

fn dispensed(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    console::run(session, SHRINE);
    let summoned = synced_command(session, TRIGGER, SETTLE);
    step_ticks_in_phase(session, summoned, DISPENSE_TICKS);
    console::run(session, CHARGING);
    step_ticks_in_phase(session, summoned, CHARGE_TICKS);
    console::run(session, CHARGING);
    step_ticks_in_phase(session, summoned, REMAINING_CHARGE_TICKS);
    console::run(session, UNLEASHED);
    console::run(session, SHRINE_CLEAR);
    finish(session, summoned);
}

fn teamed(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    console::run(session, HALL);
    console::run(session, TEAM);
    let summoned = synced_command(session, TEAMED, SETTLE);
    let boss = last_spawned(session, WITHER);
    step_ticks_in_phase(session, summoned, TEAM_TICKS);
    console::run(session, RETITLED);
    session.step(
        "names the teamed wither with a tag",
        &[use_on(boss)],
        SETTLE,
    );
    console::run(session, DISBANDED);
    finish(session, summoned);
}

fn scaled(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    console::run(session, HEIGHTS);
    let summoned = synced_command(session, GIANT, SETTLE);
    step_ticks_in_phase(session, summoned, BLAST_TICKS);
    console::run(session, CRATER);
    console::run(session, LIT_RING);
    finish(session, summoned);
}
