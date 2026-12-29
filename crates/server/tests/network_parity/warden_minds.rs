use std::time::Duration;

use calcite_data::Direction;

use super::commands::{self, step_ticks_in_phase, synced_command};
use super::interaction::Sequence;
use super::join::Session;
use super::waits::STEP;

const SETTLE: Duration = Duration::from_millis(1500);
const DYING_TICKS: u64 = 25;
const SIDE: f32 = 0.5;

const CELL: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule natural_health_regeneration false",
    "gamerule mob_drops false",
    "gamerule block_drops false",
    "difficulty normal",
    "fill 207 -60 27 233 -52 53 minecraft:stone",
    "fill 209 -52 29 231 -52 51 minecraft:honey_block",
    "fill 220 -60 40 220 -58 40 minecraft:air",
    "setblock 220 -61 40 minecraft:honey_block",
    "tick freeze",
];
const WATCHER: &[&str] = &["gamemode creative @s", "tp @s 200.5 -60 40.5 -90 0"];
const FAR_POCKET: &[&str] = &[
    "fill 231 -60 40 232 -59 41 minecraft:air",
    "effect give @s minecraft:darkness infinite 0 true",
    "tp @s 232.5 -60 40.5 90 0",
    "gamemode survival @s",
    "item replace entity @s weapon.mainhand with stone 64",
];
const NEAR_POCKET: &[&str] = &[
    "fill 225 -60 40 225 -59 40 minecraft:air",
    "setblock 225 -61 40 minecraft:honey_block",
    "effect give @s minecraft:darkness infinite 0 true",
    "tp @s 225.5 -60 40.5 90 0",
    "gamemode survival @s",
];
const OPEN_POCKET: &[&str] = &[
    "fill 231 -60 40 232 -59 41 minecraft:air",
    "tp @s 232.5 -60 40.5 90 0",
    "gamemode survival @s",
];
const SIDE_POCKET: &[&str] = &[
    "fill 221 -60 40 222 -58 40 minecraft:air",
    "fill 221 -61 40 222 -61 40 minecraft:honey_block",
    "effect give @s minecraft:darkness infinite 0 true",
    "tp @s 222.5 -60 40.5 90 0",
    "gamemode survival @s",
    "item replace entity @s weapon.mainhand with stone 64",
];
const CELL_CLEAR: &[&str] = &[
    "tp @s 200.5 -60 40.5",
    "gamemode creative @s",
    "effect clear @s",
    "kill @e[type=warden]",
    "kill @e[type=item]",
    "kill @e[type=marker]",
    "kill @e[type=snowball]",
    "fill 207 -60 27 233 -52 53 minecraft:air",
    "fill 220 -61 40 225 -61 40 minecraft:grass_block",
    "tick unfreeze",
];

const DIGGER: &str = "summon warden 220.5 -60 40.5 {UUID:[I;7,22,2,1],Rotation:[90f,0f]}";
const DIGGER_THERE: &[&str] = &["execute if entity 00000007-0000-0016-0000-000200000001"];

const EMERGER: &str = r#"summon warden 220.5 -60 40.5 {UUID:[I;7,22,2,2],Rotation:[90f,0f],DeathLootTable:"minecraft:empty",Brain:{memories:{"minecraft:is_emerging":{value:{},ttl:134L},"minecraft:dig_cooldown":{value:{},ttl:1200L}}}}"#;
const EMERGER_HIT: &[&str] = &[
    "damage 00000007-0000-0016-0000-000200000002 5 minecraft:generic",
    "data get entity 00000007-0000-0016-0000-000200000002 Health",
];
const EMERGER_KILL: &[&str] = &["kill 00000007-0000-0016-0000-000200000002"];

const RISER: &str = r#"summon warden 220.5 -60 40.5 {Silent:1b,UUID:[I;7,22,2,5],Rotation:[90f,0f],DeathLootTable:"minecraft:empty",Brain:{memories:{"minecraft:is_emerging":{value:{},ttl:134L},"minecraft:dig_cooldown":{value:{},ttl:1200L}}}}"#;
const RISER_LOOKS: &[&str] = &[
    "damage 00000007-0000-0016-0000-000200000005 5 minecraft:generic",
    "data get entity 00000007-0000-0016-0000-000200000005 Health",
    "data get entity 00000007-0000-0016-0000-000200000005 Brain.memories",
];

const MARKER: &str = "summon marker 220.5 -50 40.5 {UUID:[I;7,22,9,1]}";
const ROARER: &str = r#"summon warden 220.5 -60 40.5 {Silent:1b,UUID:[I;7,22,2,3],Rotation:[-90f,0f],DeathLootTable:"minecraft:empty",Brain:{memories:{"minecraft:dig_cooldown":{value:{},ttl:1200L},"minecraft:sniff_cooldown":{value:{},ttl:100000L}}}}"#;
const PROVOKE: &[&str] = &[
    "damage 00000007-0000-0016-0000-000200000003 1 minecraft:mob_projectile by 00000007-0000-0016-0000-000900000001 from @s",
    "data get entity 00000007-0000-0016-0000-000200000003 anger",
    "data get entity 00000007-0000-0016-0000-000200000003 Health",
];
const ROARER_ANGER: &[&str] = &["data get entity 00000007-0000-0016-0000-000200000003 anger"];
const BOOMED: &[&str] = &[
    "data get entity @s Health",
    "data get entity @s Motion",
    "data get entity 00000007-0000-0016-0000-000200000003 anger",
];

const DARKENER: &str = r#"summon warden 220.5 -60 40.5 {Silent:1b,UUID:[I;7,22,2,7],Rotation:[-90f,0f],DeathLootTable:"minecraft:empty",Brain:{memories:{"minecraft:dig_cooldown":{value:{},ttl:1200L},"minecraft:sniff_cooldown":{value:{},ttl:100000L}}}}"#;
const DARKENED: &[&str] = &["data get entity @s active_effects"];
const LISTENER: &str = r#"summon warden 220.5 -60 40.5 {Silent:1b,UUID:[I;7,22,2,4],Rotation:[-90f,0f],DeathLootTable:"minecraft:empty",Brain:{memories:{"minecraft:dig_cooldown":{value:{},ttl:1200L},"minecraft:sniff_cooldown":{value:{},ttl:100000L}}}}"#;
const SNOWBALL: &str = "summon snowball 221.5 -58.5 40.5 {UUID:[I;7,22,9,2],Owner:[I;-982590778,288635462,-1486187044,-1744291595],Motion:[0.0d,-0.5d,0.0d]}";
const HEARD: &[&str] = &[
    "data get entity 00000007-0000-0016-0000-000200000004 anger",
    "data get entity 00000007-0000-0016-0000-000200000004 listener",
    "data get entity 00000007-0000-0016-0000-000200000004 Brain.memories",
];
const PLACED_ON: [i32; 3] = [221, -61, 40];

const SNIFFER: &str = r#"summon warden 220.5 -60 40.5 {Silent:1b,UUID:[I;7,22,2,6],Rotation:[-90f,0f],DeathLootTable:"minecraft:empty",Brain:{memories:{"minecraft:dig_cooldown":{value:{},ttl:1200L},"minecraft:sniff_cooldown":{value:{},ttl:40L}}}}"#;
const SNIFFING: &[&str] = &[
    "data get entity 00000007-0000-0016-0000-000200000006 anger",
    r#"data get entity 00000007-0000-0016-0000-000200000006 Brain.memories."minecraft:is_sniffing""#,
];
const SNIFFED: &[&str] = &[
    "data get entity 00000007-0000-0016-0000-000200000006 anger",
    "data get entity 00000007-0000-0016-0000-000200000006 Brain.memories",
];

fn cell(session: &mut Session, extra: &[&str]) {
    session.transcript.confirm_teleports = true;
    commands::run(session, CELL);
    commands::run(session, extra);
    session.listen("the cell settles", SETTLE);
}

fn clear(session: &mut Session, summoned: u64) {
    commands::run(session, &CELL_CLEAR[..4]);
    step_ticks_in_phase(session, summoned, DYING_TICKS);
    commands::run(session, &CELL_CLEAR[4..]);
    session.listen("the cell clears", SETTLE);
}

pub fn digs(session: &mut Session) {
    cell(session, WATCHER);
    let summoned = synced_command(session, DIGGER, SETTLE);
    step_ticks_in_phase(session, summoned, 2);
    commands::run(session, DIGGER_THERE);
    step_ticks_in_phase(session, summoned, 1);
    commands::run(session, DIGGER_THERE);
    step_ticks_in_phase(session, summoned, 100);
    commands::run(session, DIGGER_THERE);
    step_ticks_in_phase(session, summoned, 1);
    commands::run(session, DIGGER_THERE);
    clear(session, summoned);
}

pub fn emerges(session: &mut Session) {
    cell(session, WATCHER);
    let summoned = synced_command(session, EMERGER, SETTLE);
    step_ticks_in_phase(session, summoned, 2);
    commands::run(session, EMERGER_HIT);
    step_ticks_in_phase(session, summoned, 60);
    commands::run(session, EMERGER_HIT);
    commands::run(session, EMERGER_KILL);
    clear(session, summoned);
}

pub fn rises(session: &mut Session) {
    cell(session, WATCHER);
    let summoned = synced_command(session, RISER, SETTLE);
    step_ticks_in_phase(session, summoned, 131);
    commands::run(session, RISER_LOOKS);
    for _ in 0..6 {
        step_ticks_in_phase(session, summoned, 1);
    }
    commands::run(session, RISER_LOOKS);
    clear(session, summoned);
}

pub fn roars(session: &mut Session) {
    cell(session, FAR_POCKET);
    commands::run(session, &[MARKER]);
    let summoned = synced_command(session, ROARER, SETTLE);
    step_ticks_in_phase(session, summoned, 5);
    commands::run(session, PROVOKE);
    step_ticks_in_phase(session, summoned, 3);
    step_ticks_in_phase(session, summoned, 90);
    commands::run(session, ROARER_ANGER);
    step_ticks_in_phase(session, summoned, 200);
    step_ticks_in_phase(session, summoned, 40);
    commands::run(session, BOOMED);
    clear(session, summoned);
}

pub fn darkens(session: &mut Session) {
    cell(session, OPEN_POCKET);
    let summoned = synced_command(session, DARKENER, SETTLE);
    step_ticks_in_phase(session, summoned, 125);
    commands::run(session, DARKENED);
    clear(session, summoned);
}

pub fn hears(session: &mut Session) {
    let operator = Sequence::default();
    cell(session, SIDE_POCKET);
    let summoned = synced_command(session, LISTENER, SETTLE);
    step_ticks_in_phase(session, summoned, 5);
    commands::run(session, &[SNOWBALL]);
    step_ticks_in_phase(session, summoned, 20);
    commands::run(session, HEARD);
    step_ticks_in_phase(session, summoned, 40);
    session.step(
        "places a block the warden hears",
        &[operator.place_beside(PLACED_ON, Direction::Up, SIDE)],
        STEP,
    );
    step_ticks_in_phase(session, summoned, 20);
    commands::run(session, HEARD);
    clear(session, summoned);
}

pub fn sniffs(session: &mut Session) {
    cell(session, NEAR_POCKET);
    let summoned = synced_command(session, SNIFFER, SETTLE);
    step_ticks_in_phase(session, summoned, 45);
    commands::run(session, SNIFFING);
    step_ticks_in_phase(session, summoned, 90);
    commands::run(session, SNIFFED);
    clear(session, summoned);
}
