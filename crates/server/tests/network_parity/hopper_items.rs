use std::net::SocketAddr;

use super::commands;
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scattered_scenarios;
use super::waits::STEP;

const FALL_TICKS: u64 = 24;
const COOLDOWN_TICKS: u64 = 10;

const SETUP: &[&str] = &[
    "gamerule random_tick_speed 0",
    "tp @s 0.5 -60 10.5 180 0",
    "tick freeze",
    "setblock 2 -60 2 minecraft:hopper",
    "setblock 4 -60 2 minecraft:hopper",
    "setblock 6 -60 2 minecraft:hopper[enabled=false]",
    "setblock 8 -60 2 minecraft:hopper",
    "setblock 8 -61 2 minecraft:chest",
    r#"data merge block 4 -60 2 {Items:[{Slot:0b,id:"minecraft:dirt",count:64},{Slot:1b,id:"minecraft:dirt",count:64},{Slot:2b,id:"minecraft:dirt",count:64},{Slot:3b,id:"minecraft:dirt",count:64},{Slot:4b,id:"minecraft:apple",count:60}]}"#,
    r#"data merge block 8 -60 2 {Items:[{Slot:0b,id:"minecraft:stick",count:2}]}"#,
    "setblock 10 -60 2 minecraft:hopper",
    "setblock 11 -60 2 minecraft:stone",
    "setblock 13 -60 2 minecraft:hopper",
    "setblock 14 -60 2 minecraft:stone",
];

const NEIGHBOURS: &[&str] = &[
    r#"summon minecraft:item 11.2 -59.0 2.5 {Item:{id:"minecraft:apple",count:5},Motion:[0.0d,0.0d,0.0d],UUID:[I;5,5,5,5]}"#,
    r#"summon minecraft:item 14.2 -59.0 2.5 {Item:{id:"minecraft:apple",count:5},Motion:[0.0d,0.0d,0.0d],UUID:[I;5,5,5,6]}"#,
];

const DROPS: &[(&str, &str)] = &[
    (
        "2 -60 2",
        r#"summon minecraft:item 2.5 -59.2 2.5 {Item:{id:"minecraft:apple",count:3},Motion:[0.0d,0.0d,0.0d],UUID:[I;5,5,5,1]}"#,
    ),
    (
        "4 -60 2",
        r#"summon minecraft:item 4.5 -58.4 2.5 {Item:{id:"minecraft:apple",count:10},Motion:[0.0d,0.0d,0.0d],UUID:[I;5,5,5,2]}"#,
    ),
    (
        "6 -60 2",
        r#"summon minecraft:item 6.5 -59.2 2.5 {Item:{id:"minecraft:apple",count:2},Motion:[0.0d,0.0d,0.0d],UUID:[I;5,5,5,3]}"#,
    ),
    (
        "8 -60 2",
        r#"summon minecraft:item 8.5 -57.0 2.5 {Item:{id:"minecraft:egg",count:1},Motion:[0.0d,0.0d,0.0d],UUID:[I;5,5,5,4]}"#,
    ),
    (
        "10 -60 2",
        r#"summon minecraft:item 10.5 -58.4 2.5 {Item:{id:"minecraft:apple",count:10},Motion:[0.0d,0.0d,0.0d],UUID:[I;5,5,5,7]}"#,
    ),
    (
        "13 -60 2",
        r#"summon minecraft:item 13.5 -58.2 2.5 {Item:{id:"minecraft:apple",count:10},Motion:[0.0d,0.0d,0.0d],UUID:[I;5,5,5,8]}"#,
    ),
];

const RECORD_FIRST: &[&str] = &[
    r#"setblock 2 -60 6 minecraft:hopper[facing=east]{Items:[{Slot:0b,id:"minecraft:music_disc_13",count:1}]}"#,
    "setblock 3 -60 6 minecraft:jukebox",
    "setblock 5 -60 6 minecraft:hopper",
];
const RECORD_FIRST_ITEM: &str = r#"summon minecraft:item 5.5 -59.2 6.5 {Item:{id:"minecraft:apple",count:1},NoGravity:1b,Motion:[0.0d,0.0d,0.0d],UUID:[I;5,5,6,1]}"#;
const ITEM_FIRST: &[&str] = &[
    "setblock 8 -60 6 minecraft:hopper",
    r#"setblock 10 -60 6 minecraft:hopper[facing=east]{Items:[{Slot:0b,id:"minecraft:music_disc_cat",count:1}]}"#,
    "setblock 11 -60 6 minecraft:jukebox",
];
const ITEM_FIRST_ITEM: &str = r#"summon minecraft:item 8.5 -59.2 6.5 {Item:{id:"minecraft:apple",count:1},NoGravity:1b,Motion:[0.0d,0.0d,0.0d],UUID:[I;5,5,6,2]}"#;
const COOKED: &[&str] = &[
    r#"setblock 13 -60 6 minecraft:campfire{Items:[{Slot:0b,id:"minecraft:beef",count:1}],CookingTimes:[I;599,0,0,0],CookingTotalTimes:[I;600,0,0,0]}"#,
    "setblock 13 -61 6 minecraft:hopper",
];
const ORDER_CHECKS: &[&str] = &[
    r#"tellraw @s {"nbt":"Items","block":"5 -60 6"}"#,
    r#"tellraw @s {"nbt":"Items","block":"8 -60 6"}"#,
    r#"tellraw @s {"nbt":"Items","block":"13 -61 6"}"#,
];
const ORDER_CLEANUP: &[&str] = &[
    "setblock 3 -60 6 minecraft:air",
    "setblock 11 -60 6 minecraft:air",
    "setblock 13 -60 6 minecraft:air",
];

fn settle_in_order(session: &mut Session) {
    for command in RECORD_FIRST {
        run(session, command);
    }
    commands::synced_command(session, RECORD_FIRST_ITEM, STEP);
    commands::step_ticks_on_sync(session, session.transcript.time_syncs + 1, 1);
    for command in ITEM_FIRST {
        run(session, command);
    }
    commands::synced_command(session, ITEM_FIRST_ITEM, STEP);
    commands::step_ticks_on_sync(session, session.transcript.time_syncs + 1, 1);
    for command in COOKED {
        run(session, command);
    }
    commands::step_ticks_on_sync(session, session.transcript.time_syncs + 1, 1);
    for command in ORDER_CHECKS {
        run(session, command);
    }
    commands::step_ticks_on_sync(session, session.transcript.time_syncs + 1, COOLDOWN_TICKS);
    for command in ORDER_CLEANUP {
        run(session, command);
    }
}

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scattered_scenarios(
        (vanilla, None),
        (ours, None),
        "hopper_items",
        &[(OPERATOR, hoppers)],
    )
}

fn run(session: &mut Session, command: &str) {
    commands::run(session, &[command]);
}

fn hoppers(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    for command in SETUP {
        run(session, command);
    }
    for neighbour in NEIGHBOURS {
        commands::synced_command(session, neighbour, STEP);
    }
    commands::step_ticks_on_sync(session, session.transcript.time_syncs + 1, 2);
    for (hopper, drop) in DROPS {
        commands::synced_command(session, drop, STEP);
        commands::step_ticks_on_sync(session, session.transcript.time_syncs + 1, FALL_TICKS);
        run(
            session,
            &format!(r#"tellraw @s {{"nbt":"Items","block":"{hopper}"}}"#),
        );
        run(
            session,
            &format!(
                r#"tellraw @s {{"nbt":"Item","entity":"@e[type=item,limit=1,sort=nearest,x={hopper_x}.5,y=-60,z=2.5,distance=..3]"}}"#,
                hopper_x = hopper.split(' ').next().unwrap_or("0")
            ),
        );
    }
    run(session, r#"tellraw @s {"nbt":"Items","block":"8 -61 2"}"#);
    for index in 5..=6 {
        run(
            session,
            &format!(
                r#"tellraw @s {{"nbt":"Item","entity":"@e[nbt={{UUID:[I;5,5,5,{index}]}},limit=1]"}}"#
            ),
        );
    }
    settle_in_order(session);
    run(session, "kill @e[type=item]");
    run(session, "tick unfreeze");
}
