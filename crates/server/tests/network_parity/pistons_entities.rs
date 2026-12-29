use std::net::SocketAddr;

use super::commands;
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scattered_scenarios;
use super::waits::STEP;

const SETTLE_TICKS: u64 = 6;
const PUSH_TICKS: u64 = 4;
const LANDING_TICKS: u64 = 2;

const SETUP: &[&str] = &[
    "gamerule random_tick_speed 0",
    "tp @s 0.5 -60 30.5 180 0",
    "setblock 0 -60 20 piston[facing=east]",
    "setblock 1 -60 20 stone",
    "setblock 6 -60 20 piston[facing=up]",
    "setblock 6 -59 20 stone",
    "setblock 12 -60 20 piston[facing=east]",
    "setblock 13 -60 20 slime_block",
    "setblock 18 -60 20 piston[facing=east]",
    "setblock 19 -60 20 honey_block",
    "setblock 25 -60 20 redstone_block",
    "setblock 24 -60 20 sticky_piston[facing=west,extended=true]",
    "setblock 23 -60 20 piston_head[facing=west,type=sticky]",
    "setblock 22 -60 20 honey_block",
    "setblock 30 -60 20 piston[facing=up]",
    "setblock 30 -59 20 stone",
    "setblock 36 -58 20 piston[facing=down]",
    "setblock 36 -59 20 slime_block",
    "tick freeze",
];

const MOVERS: &[&str] = &[
    r#"summon minecraft:armor_stand 2.5 -60 20.5 {Silent:1b,UUID:[I;9,9,9,1],Tags:["pushed"]}"#,
    r#"summon minecraft:item 6.5 -58 20.5 {Item:{id:"minecraft:apple",count:1},PickupDelay:32767s,UUID:[I;9,9,9,2],Tags:["pushed"]}"#,
    r#"summon minecraft:armor_stand 14.5 -60 20.5 {Silent:1b,UUID:[I;9,9,9,3],Tags:["pushed"]}"#,
    r#"summon minecraft:item 19.5 -59.0625 20.5 {Item:{id:"minecraft:stick",count:1},PickupDelay:32767s,UUID:[I;9,9,9,4],Tags:["pushed"]}"#,
    r#"summon minecraft:area_effect_cloud 2.5 -60 20.5 {Duration:600,UUID:[I;9,9,9,5],Tags:["pushed"]}"#,
    r#"summon minecraft:item 22.5 -59.0625 20.5 {Item:{id:"minecraft:egg",count:1},PickupDelay:32767s,UUID:[I;9,9,9,6],Tags:["pushed"]}"#,
    r#"summon minecraft:arrow 36.5 -59.9 20.5 {pickup:0b,Motion:[0.0d,0.0d,0.0d],UUID:[I;9,9,9,7],Tags:["pushed"]}"#,
];

const LANDING: &[&str] = &[
    "setblock 42 -61 20 honey_block",
    "setblock 42 -58 20 piston[facing=down]",
    "setblock 42 -59 20 stone",
    r#"summon minecraft:item 42.5 -59.25 20.5 {Item:{id:"minecraft:stick",count:1},PickupDelay:32767s,NoGravity:1b,Tags:["landing"]}"#,
];

const FALLING: &[&str] = &[
    "setblock 50 -58 20 piston[facing=down]",
    "setblock 50 -59 20 stone",
    r#"summon minecraft:zombie 50.7 -60 20.5 {IsBaby:1b,NoAI:1b,Silent:1b,PersistenceRequired:1b,DeathLootTable:"minecraft:empty",Tags:["landing"]}"#,
    r#"summon minecraft:falling_block 50.5 -59.25 20.5 {BlockState:{Name:"minecraft:stone"},NoGravity:1b,Time:1,DropItem:0b,HurtEntities:1b,FallHurtAmount:2.0f,FallHurtMax:40,fall_distance:10.0d,Tags:["landing"]}"#,
];

const PIG: &[&str] = &[
    "setblock 46 -60 26 snow[layers=2]",
    "setblock 46 -58 26 piston[facing=down]",
    r#"summon minecraft:pig 46.5 -59.25 26.5 {NoAI:1b,Silent:1b,NoGravity:1b,PersistenceRequired:1b,DeathLootTable:"minecraft:empty",fall_distance:10.0d,Tags:["landing"]}"#,
];

const CART: &[&str] = &[
    "fill 52 -63 10 72 -61 30 obsidian",
    "setblock 62 -58 20 piston[facing=down]",
    "setblock 62 -57 20 rail",
    r#"summon minecraft:tnt_minecart 62.5 -59.25 20.5 {NoGravity:1b,fall_distance:10.0d,Tags:["landing"]}"#,
];

const SHULKER: &[&str] = &[
    "setblock 56 -60 34 piston[facing=east]",
    r#"summon minecraft:shulker 57.5 -60 34.5 {NoAI:1b,Silent:1b,PersistenceRequired:1b,DeathLootTable:"minecraft:empty",UUID:[I;9,9,9,8],Tags:["landing"]}"#,
];
const SHULKER_REPORT: &str = r#"tellraw @s [{"nbt":"Pos","entity":"@e[nbt={UUID:[I;9,9,9,8]},limit=1]"},{"nbt":"AttachFace","entity":"@e[nbt={UUID:[I;9,9,9,8]},limit=1]"}]"#;
const CART_POWER: &[&str] = &[
    "setblock 63 -58 20 redstone_block",
    "setblock 63 -57 20 rail",
];

const CART_GONE: &[&str] = &[
    "fill 62 -60 20 63 -57 20 air",
    "fill 52 -63 10 72 -61 30 dirt",
    "fill 52 -61 10 72 -61 30 grass_block",
];

const POWER: &[&str] = &[
    "setblock -1 -60 20 redstone_block",
    "setblock 6 -60 21 redstone_block",
    "setblock 11 -60 20 redstone_block",
    "setblock 17 -60 20 redstone_block",
    "setblock 36 -57 20 redstone_block",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scattered_scenarios(
        (vanilla, None),
        (ours, None),
        "pistons_entities",
        &[(OPERATOR, pistons)],
    )
}

fn run(session: &mut Session, command: &str) {
    commands::run(session, &[command]);
}

fn report(session: &mut Session, count: usize) {
    for index in 1..=count {
        let entity = format!("@e[nbt={{UUID:[I;9,9,9,{index}]}},limit=1]");
        run(
            session,
            &format!(
                r#"tellraw @s [{{"nbt":"Pos","entity":"{entity}"}},{{"nbt":"Motion","entity":"{entity}"}},{{"nbt":"OnGround","entity":"{entity}"}}]"#
            ),
        );
    }
}

fn pistons(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    for command in SETUP {
        run(session, command);
    }
    for mover in MOVERS {
        commands::synced_command(session, mover, STEP);
    }
    commands::step_ticks_on_sync(session, session.transcript.time_syncs + 1, SETTLE_TICKS);
    for command in POWER {
        run(session, command);
    }
    commands::step_ticks_on_sync(session, session.transcript.time_syncs + 1, PUSH_TICKS);
    report(session, MOVERS.len());
    run(session, "setblock 25 -60 20 air");
    commands::step_ticks_on_sync(session, session.transcript.time_syncs + 1, PUSH_TICKS);
    report(session, MOVERS.len());
    run(session, "tp @s 30.5 -58 20.5 180 0");
    run(session, "setblock 29 -60 20 redstone_block");
    commands::step_ticks_on_sync(session, session.transcript.time_syncs + 1, PUSH_TICKS);
    run(
        session,
        r#"tellraw @s [{"nbt":"Pos","entity":"@s"},{"nbt":"OnGround","entity":"@s"}]"#,
    );
    run(session, "kill @e[tag=pushed]");
    run(session, "kill @e[type=item]");
    land_pushed_item(session);
    run(session, "tick unfreeze");
}

fn land_pushed_item(session: &mut Session) {
    for command in LANDING {
        commands::synced_command(session, command, STEP);
    }
    run(session, "setblock 42 -57 20 redstone_block");
    commands::step_ticks_on_sync(session, session.transcript.time_syncs + 1, LANDING_TICKS);
    run(session, "kill @e[tag=landing]");
    commands::step_ticks_on_sync(session, session.transcript.time_syncs + 1, PUSH_TICKS);
    land_pushed(session, FALLING, &["setblock 50 -57 20 redstone_block"]);
    land_pushed(session, PIG, &["setblock 46 -57 26 redstone_block"]);
    land_pushed(session, CART, CART_POWER);
    for command in CART_GONE {
        run(session, command);
    }
    push_shulker(session);
}

fn push_shulker(session: &mut Session) {
    for command in SHULKER {
        commands::synced_command(session, command, STEP);
    }
    run(session, "setblock 55 -60 34 redstone_block");
    commands::step_ticks_on_sync(session, session.transcript.time_syncs + 1, LANDING_TICKS);
    run(session, SHULKER_REPORT);
    run(session, "kill @e[tag=landing]");
    run(session, "fill 55 -60 34 58 -60 34 air");
    commands::step_ticks_on_sync(session, session.transcript.time_syncs + 1, PUSH_TICKS);
}

fn land_pushed(session: &mut Session, scene: &[&str], power: &[&str]) {
    for command in scene {
        commands::synced_command(session, command, STEP);
    }
    for command in power {
        run(session, command);
    }
    commands::step_ticks_on_sync(session, session.transcript.time_syncs + 1, LANDING_TICKS);
    run(session, "kill @e[tag=landing]");
    run(session, "kill @e[type=item]");
    commands::step_ticks_on_sync(session, session.transcript.time_syncs + 1, PUSH_TICKS);
}
