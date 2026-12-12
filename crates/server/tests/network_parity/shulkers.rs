use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play;

use super::commands::{step_ticks_in_phase, synced_command};
use super::farm::{alone, commands, freeze};
use super::join::Session;
use super::party::{Party, compare_parties};
use super::players::OPERATOR;
use super::sight::punch;

const SETTLE: Duration = Duration::from_millis(1500);
const DYING: Duration = Duration::from_millis(3500);
const SETUP: &[&str] = &[
    "difficulty normal",
    "gamerule random_tick_speed 0",
    "gamerule natural_health_regeneration false",
    "gamemode creative",
    "tp @s 0.5 -60 0.5 0 0",
    "fill -12 -61 -12 12 -61 12 minecraft:stone",
    "fill 6 -60 0 6 -58 0 minecraft:stone",
    "setblock 10 -58 0 minecraft:stone",
    "fill -8 -60 6 -8 -58 10 minecraft:stone",
];
const FACES: &[&str] = &[
    "summon shulker 5 -60 0 {NoAI:1b,Silent:1b,UUID:[I;7,20,1,1],Rotation:[0f,0f],AttachFace:5b,Peek:30b,Color:0b}",
    "summon shulker 7 -60 0 {NoAI:1b,Silent:1b,UUID:[I;7,20,1,2],Rotation:[0f,0f],AttachFace:4b,Peek:100b,Color:5b}",
    "summon shulker 6 -60 1 {NoAI:1b,Silent:1b,UUID:[I;7,20,1,3],Rotation:[0f,0f],AttachFace:2b,Peek:50b,Color:10b}",
    "summon shulker 6 -60 -1 {NoAI:1b,Silent:1b,UUID:[I;7,20,1,4],Rotation:[0f,0f],AttachFace:3b,Peek:0b,Color:15b}",
    "summon shulker 6 -57 0 {NoAI:1b,Silent:1b,UUID:[I;7,20,1,5],Rotation:[0f,0f],AttachFace:0b,Peek:20b,Color:16b}",
    "summon shulker 10 -59 0 {NoAI:1b,Silent:1b,UUID:[I;7,20,1,6],Rotation:[0f,0f],AttachFace:1b,Peek:100b,Color:7b}",
    "summon shulker -4 -60 -4 {NoAI:1b,Silent:1b,UUID:[I;7,20,1,7],Rotation:[0f,0f],AttachFace:1b,Peek:-20b,Color:20b}",
];
const SETTLE_TICKS: u64 = 25;
const FACE_LOOKS: &[&str] = &[
    "data get entity 00000007-0000-0014-0000-000100000001",
    "data get entity 00000007-0000-0014-0000-000100000002 AttachFace",
    "data get entity 00000007-0000-0014-0000-000100000003 AttachFace",
    "data get entity 00000007-0000-0014-0000-000100000004 Peek",
    "data get entity 00000007-0000-0014-0000-000100000005 Color",
    "data get entity 00000007-0000-0014-0000-000100000006 AttachFace",
    "data get entity 00000007-0000-0014-0000-000100000007",
];
const PAIR: &[&str] = &[
    r#"summon shulker -3 -60 3 {NoAI:1b,UUID:[I;7,20,2,1],Rotation:[0f,0f],Peek:0b,DeathLootTable:"minecraft:entities/shulker",DeathLootTableSeed:3L}"#,
    r#"summon shulker -3 -60 -3 {NoAI:1b,UUID:[I;7,20,2,2],Rotation:[0f,0f],Peek:100b,DeathLootTable:"minecraft:entities/shulker",DeathLootTableSeed:4L}"#,
];
const BLOWS: &[&str] = &[
    "damage 00000007-0000-0014-0000-000200000001 4 minecraft:generic",
    "damage 00000007-0000-0014-0000-000200000002 4 minecraft:player_attack by @s",
    "data get entity 00000007-0000-0014-0000-000200000001 Health",
    "data get entity 00000007-0000-0014-0000-000200000002 Health",
    "tick step 25",
];
const ARROWS: &[&str] = &[
    "summon arrow -5 -59.75 3.5 {UUID:[I;7,20,3,1],Motion:[1.0d,0.0d,0.0d]}",
    "summon arrow -5 -59.75 -2.5 {UUID:[I;7,20,3,2],Motion:[1.0d,0.0d,0.0d]}",
];
const ARROW_TICKS: u64 = 30;
const ARROW_LOOKS: &[&str] = &[
    "data get entity 00000007-0000-0014-0000-000200000001 Health",
    "data get entity 00000007-0000-0014-0000-000200000002 Health",
    "data get entity 00000007-0000-0014-0000-000300000001 Pos",
    "data get entity 00000007-0000-0014-0000-000300000001 inGround",
    "kill @e[type=arrow]",
];
const LIFT: &[&str] = &[
    "summon shulker -6 -60 0 {NoAI:1b,Silent:1b,UUID:[I;7,20,4,1],Rotation:[0f,0f],Peek:0b}",
    r#"summon item -5.5 -59 0.5 {UUID:[I;7,20,4,2],Item:{id:"minecraft:stone",count:1},PickupDelay:32767s}"#,
];
const RESTING_TICKS: u64 = 5;
const OPENED: &[&str] = &["data merge entity 00000007-0000-0014-0000-000400000001 {Peek:100b}"];
const LIFTED: &[&str] = &[
    "data get entity 00000007-0000-0014-0000-000400000002 Pos",
    "data get entity 00000007-0000-0014-0000-000400000001 Peek",
];
const PREY: &str = "summon pig -6 -60 -8 {NoAI:1b,Silent:1b,UUID:[I;7,20,5,1],Rotation:[0f,0f]}";
const BULLETS: &[&str] = &[
    PREY,
    "summon shulker_bullet -6 -59.8 -4 {UUID:[I;7,20,5,2],Owner:[I;7,20,1,1],Target:[I;7,20,5,1],TXD:0.0d,TYD:0.0d,TZD:-0.3d,Motion:[0.0d,0.0d,-0.3d]}",
    "summon shulker_bullet -6 -59.5 8 {UUID:[I;7,20,5,3],NoGravity:1b,Motion:[-0.3d,0.0d,0.0d]}",
];
const FLIGHT_TICKS: u64 = 40;
const PREY_LOOKS: &[&str] = &[
    "data get entity 00000007-0000-0014-0000-000500000001 Health",
    "data get entity 00000007-0000-0014-0000-000500000001 active_effects",
    "data get entity 00000007-0000-0014-0000-000500000001 Pos",
    "gamemode survival",
];
const AT_PLAYER: &str = "summon shulker_bullet 3.5 -59.2 0.5 {UUID:[I;7,20,5,4],TXD:-0.3d,TYD:0.0d,TZD:0.0d,Motion:[-0.3d,0.0d,0.0d]}";
const AIMED: &[&str] =
    &["data modify entity 00000007-0000-0014-0000-000500000004 Target set from entity @s UUID"];
const PLAYER_TICKS: u64 = 20;
const CURED: &[&str] = &["effect clear @s", "gamemode creative"];
const STILL: &[&str] =
    &["summon shulker_bullet 2 -59 0.5 {UUID:[I;7,20,5,5],NoGravity:1b,Dir:3b,Steps:7}"];
const STILL_LOOKS: &[&str] = &["data get entity 00000007-0000-0014-0000-000500000005"];
const KILLS: &[&str] = &[
    "kill 00000007-0000-0014-0000-000200000001",
    "kill 00000007-0000-0014-0000-000200000002",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), "shulkers", shell)
}

fn shell(party: &mut Party<'_>) {
    alone(party);
    party.confirm_teleports(OPERATOR);
    commands(party, SETUP, SETTLE);
    freeze(party);
    summon_then_step(party.session(OPERATOR), FACES, SETTLE_TICKS);
    commands(party, FACE_LOOKS, SETTLE);
    summon_then_step(party.session(OPERATOR), PAIR, SETTLE_TICKS);
    commands(party, BLOWS, SETTLE);
    summon_then_step(party.session(OPERATOR), ARROWS, ARROW_TICKS);
    commands(party, ARROW_LOOKS, SETTLE);
    let lifter = summon_then_step(party.session(OPERATOR), LIFT, RESTING_TICKS);
    commands(party, OPENED, SETTLE);
    step_ticks_in_phase(party.session(OPERATOR), lifter, SETTLE_TICKS);
    commands(party, LIFTED, SETTLE);
    summon_then_step(party.session(OPERATOR), BULLETS, FLIGHT_TICKS);
    commands(party, PREY_LOOKS, SETTLE);
    let aimed = synced_command(party.session(OPERATOR), AT_PLAYER, SETTLE);
    commands(party, AIMED, SETTLE);
    step_ticks_in_phase(party.session(OPERATOR), aimed, PLAYER_TICKS);
    commands(party, CURED, SETTLE);
    let still = commands(party, STILL, SETTLE);
    commands(party, STILL_LOOKS, SETTLE);
    for bullet in still {
        party.step_for(
            OPERATOR,
            "hits the still bullet",
            &[play::attack(bullet), punch()],
            SETTLE,
        );
    }
    commands(party, KILLS, DYING);
}

fn summon_then_step(session: &mut Session, summons: &[&str], ticks: u64) -> u64 {
    let first = summons
        .iter()
        .map(|summon| synced_command(session, summon, SETTLE))
        .min()
        .expect("a batch summons something");
    step_ticks_in_phase(session, first, ticks);
    first
}
