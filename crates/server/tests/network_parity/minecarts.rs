use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play::ItemAction;

use super::boats::run;
use super::commands::step_ticks;
use super::interaction::{MAIN_HAND, Sequence, single};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scattered_scenarios;
use super::spawned::type_id;

const SAVED: &[&str] = &[
    "Pos",
    "Motion",
    "Rotation",
    "OnGround",
    "FlippedRotation",
    "HasTicked",
    "fall_distance",
];
const CARTS: [&str; 5] = [
    "minecraft:minecart",
    "minecraft:chest_minecart",
    "minecraft:furnace_minecart",
    "minecraft:hopper_minecart",
    "minecraft:tnt_minecart",
];
const ROLL_TICKS: u64 = 12;
const CHARGE_LOOK: [f32; 2] = [-90.0, 10.0];
const PASSING: Duration = Duration::from_millis(4000);
const CHARGER: &str = "item replace entity @s weapon.mainhand with iron_spear[kinetic_weapon={contact_cooldown_ticks:1000,delay_ticks:2,dismount_conditions:{max_duration_ticks:1000,min_speed:11.0f},knockback_conditions:{max_duration_ticks:1000,min_speed:5.1f},damage_conditions:{max_duration_ticks:1000,min_relative_speed:4.6f},damage_multiplier:0.95f,sound:\"minecraft:item.spear.use\"}]";
const PASSER: &str = r#"summon minecraft:minecart 8.5 -60 10.5 {Tags:["passer"],Motion:[-0.5d,0d,0d],Passengers:[{id:"minecraft:pig",NoAI:1b,Silent:1b,Tags:["passenger"],DeathLootTable:"minecraft:empty",attributes:[{id:"minecraft:max_health",base:100.0d}],Health:100.0f}]}"#;

const SETUP: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamemode survival",
    "tp @s 0.5 -60 8.5 180 0",
    "tick freeze",
    "fill 0 -60 0 14 -60 0 minecraft:rail[shape=east_west]",
    "fill 0 -60 -3 14 -60 -3 minecraft:powered_rail[shape=east_west]",
    "setblock -1 -60 -6 minecraft:stone",
    "setblock 0 -61 -6 minecraft:redstone_block",
    "fill 0 -60 -6 6 -60 -6 minecraft:powered_rail[shape=east_west]",
    "fill 0 -61 -9 3 -61 -9 minecraft:stone",
    "setblock -1 -60 -9 minecraft:stone",
    "setblock 0 -60 -9 minecraft:rail[shape=ascending_west]",
    "setblock 1 -61 -9 minecraft:rail[shape=east_west]",
    "fill 2 -61 -9 3 -61 -9 minecraft:rail[shape=east_west]",
];

const COMMAND_TRACK: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamemode creative",
    "tp @s 0.5 -60 15.5 0 0",
    "tick freeze",
    "fill 0 -60 20 0 -60 26 minecraft:rail[shape=north_south]",
    "setblock 0 -60 20 minecraft:activator_rail[shape=north_south]",
    "fill 4 -60 20 4 -60 22 minecraft:rail[shape=north_south]",
];
const COMMANDED: &str = r#"summon minecraft:command_block_minecart 0.5 -60 20.5 {Tags:["commanded"],Command:"tp @s ~ ~ ~",TrackOutput:0b}"#;
const IDLE_TICKS: u64 = 5;
const DEATH_TICKS: u64 = 20;
const COMMAND_START: &[&str] = &[
    "setblock 0 -61 20 minecraft:redstone_block",
    "data merge entity @e[tag=commanded,limit=1] {Motion:[0.0d,0.0d,0.2d]}",
];
const SEATED: &str = r#"summon minecraft:minecart 4.5 -60 21.5 {Tags:["seat"],Passengers:[{id:"minecraft:villager",NoAI:1b,Silent:1b,Tags:["seated"]}]}"#;
const FAST: &str = r#"summon minecraft:minecart 8.5 -59 21.5 {Tags:["fast"],NoGravity:1b,Motion:[0.5d,0.0d,0.0d]}"#;
const FAST_CHECK: &str = r#"execute as @e[tag=fast] if predicate {condition:"minecraft:entity_properties",entity:"this",predicate:{movement:{horizontal_speed:{min:9.0d}}}} run say fast"#;

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scattered_scenarios(
        (vanilla, None),
        (ours, None),
        "minecarts",
        &[(OPERATOR, carts), (OPERATOR, commanded)],
    )
}

fn commanded(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    for command in COMMAND_TRACK {
        run(session, command);
    }
    run(session, COMMANDED);
    step_ticks(session, IDLE_TICKS);
    for command in COMMAND_START {
        run(session, command);
    }
    step_ticks(session, 1);
    for key in ["Pos", "Rotation", "FlippedRotation"] {
        run(
            session,
            &format!(r#"tellraw @s {{"nbt":"{key}","entity":"@e[tag=commanded,limit=1]"}}"#),
        );
    }
    run(session, "kill @e[tag=commanded]");
    run(session, SEATED);
    step_ticks(session, 1);
    run(
        session,
        r#"tellraw @s {"nbt":"Pos","entity":"@e[tag=seated,limit=1]"}"#,
    );
    run(session, "kill @e[tag=seat]");
    run(session, "kill @e[tag=seated]");
    step_ticks(session, DEATH_TICKS);
    run(session, FAST);
    run(session, FAST_CHECK);
    run(session, "kill @e[tag=fast]");
    run(session, "kill @e[type=item]");
    run(session, "tick unfreeze");
}

fn show_saved(session: &mut Session, selector: &str) {
    for key in SAVED {
        run(
            session,
            &format!(r#"tellraw @s {{"nbt":"{key}","entity":"{selector}"}}"#),
        );
    }
}

fn carts(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    for kind in CARTS {
        session.transcript.hidden_mover_kinds.push(type_id(kind));
    }
    for command in SETUP {
        run(session, command);
    }
    rolling(session);
    boosting(session);
    sloping(session);
    off_track(session);
    saving(session);
    charging(session);
    run(session, "kill @e[type=item]");
    run(session, "tick unfreeze");
}

fn roll(session: &mut Session, summon: &str, tag: &str, ticks: u64) {
    roll_kept(session, summon, tag, ticks);
    run(session, &format!("kill @e[tag={tag}]"));
}

fn roll_kept(session: &mut Session, summon: &str, tag: &str, ticks: u64) {
    run(session, &format!("summon {summon}"));
    for _ in 0..ticks {
        step_ticks(session, 1);
        run(
            session,
            &format!(
                r#"tellraw @s [{{"nbt":"Pos","entity":"@e[tag={tag},limit=1]"}},{{"nbt":"Motion","entity":"@e[tag={tag},limit=1]"}},{{"nbt":"Rotation","entity":"@e[tag={tag},limit=1]"}}]"#
            ),
        );
    }
    show_saved(session, &format!("@e[tag={tag},limit=1]"));
}

fn rolling(session: &mut Session) {
    roll(
        session,
        r#"minecraft:minecart 1.5 -60 0.5 {Tags:["rolled"],Motion:[0.3d,0d,0d]}"#,
        "rolled",
        ROLL_TICKS,
    );
    roll_kept(
        session,
        r#"minecraft:chest_minecart 13.5 -60 0.5 {Tags:["laden"],UUID:[I;1,2,3,4],Motion:[-0.35d,0d,0d],Items:[{Slot:0b,id:"minecraft:stone",count:64}]}"#,
        "laden",
        ROLL_TICKS,
    );
    run(
        session,
        "data merge entity @e[tag=laden,limit=1] {Items:[]}",
    );
    run(session, "kill @e[tag=laden]");
    roll(
        session,
        r#"minecraft:hopper_minecart 6.5 -60 0.5 {Tags:["drifted"],Motion:[0.05d,0d,0.2d]}"#,
        "drifted",
        4,
    );
}

fn boosting(session: &mut Session) {
    roll(
        session,
        r#"minecraft:minecart 0.5 -60 -2.5 {Tags:["halted"],Motion:[0.2d,0d,0d]}"#,
        "halted",
        4,
    );
    roll(
        session,
        r#"minecraft:minecart 0.5 -60 -5.5 {Tags:["started"]}"#,
        "started",
        ROLL_TICKS,
    );
    roll(
        session,
        r#"minecraft:furnace_minecart 3.5 -60 -5.5 {Tags:["boosted"],Motion:[-0.1d,0d,0d]}"#,
        "boosted",
        6,
    );
}

fn sloping(session: &mut Session) {
    roll(
        session,
        r#"minecraft:minecart 0.5 -59.5 -8.5 {Tags:["sloped"]}"#,
        "sloped",
        ROLL_TICKS,
    );
}

fn off_track(session: &mut Session) {
    roll(
        session,
        r#"minecraft:minecart 4.5 -58 4.5 {Tags:["dropped"],Motion:[0.2d,0d,0.1d]}"#,
        "dropped",
        ROLL_TICKS,
    );
    roll(
        session,
        r#"minecraft:tnt_minecart 8.5 -60 4.5 {Tags:["slid"],Motion:[0.5d,0d,0d]}"#,
        "slid",
        6,
    );
}

fn saving(session: &mut Session) {
    run(
        session,
        r#"summon minecraft:minecart 10.5 -60 6.5 {Tags:["shown"],DisplayState:{Name:"minecraft:oak_log",Properties:{axis:"x"}},DisplayOffset:3,FlippedRotation:1b,HasTicked:1b}"#,
    );
    run(
        session,
        r#"summon minecraft:furnace_minecart 12.5 -60 6.5 {Tags:["fueled"],Fuel:200s,PushX:0.5d,PushZ:-0.5d}"#,
    );
    run(
        session,
        r#"summon minecraft:tnt_minecart 14.5 -60 6.5 {Tags:["armed"],fuse:30,explosion_power:2.5f,explosion_speed_factor:0.5f}"#,
    );
    run(
        session,
        r#"summon minecraft:hopper_minecart 16.5 -60 6.5 {Tags:["closed"],Enabled:0b}"#,
    );
    for (tag, keys) in [
        (
            "shown",
            &[
                "DisplayState",
                "DisplayOffset",
                "FlippedRotation",
                "HasTicked",
            ][..],
        ),
        ("fueled", &["Fuel", "PushX", "PushZ"]),
        (
            "armed",
            &["fuse", "explosion_power", "explosion_speed_factor"],
        ),
        ("closed", &["Enabled"]),
    ] {
        for key in keys {
            run(
                session,
                &format!(r#"tellraw @s {{"nbt":"{key}","entity":"@e[tag={tag},limit=1]"}}"#),
            );
        }
    }
    step_ticks(session, 2);
    for tag in ["shown", "fueled", "armed", "closed"] {
        show_saved(session, &format!("@e[tag={tag},limit=1]"));
    }
    run(
        session,
        r#"tellraw @s [{"nbt":"Fuel","entity":"@e[tag=fueled,limit=1]"},{"nbt":"fuse","entity":"@e[tag=armed,limit=1]"}]"#,
    );
    for tag in ["shown", "fueled", "armed", "closed"] {
        run(session, &format!("kill @e[tag={tag}]"));
    }
}

fn charging(session: &mut Session) {
    let hand = Sequence::default();
    run(
        session,
        "fill 2 -60 10 14 -60 10 minecraft:rail[shape=east_west]",
    );
    run(session, "tp @s 0.5 -60 10.5 -90 10");
    run(session, CHARGER);
    session.step(
        "raises the spear",
        &[hand.use_item(MAIN_HAND, CHARGE_LOOK)],
        PASSING,
    );
    run(session, "tick unfreeze");
    session.step(
        &format!("/{PASSER}"),
        &[calcite_protocol::play::chat_command(PASSER)],
        PASSING,
    );
    session.step(
        "lowers the spear",
        &[single(ItemAction::ReleaseUseItem)],
        PASSING,
    );
    run(
        session,
        r#"tellraw @s [{"nbt":"Health","entity":"@e[tag=passenger,limit=1]"},{"nbt":"Pos","entity":"@e[tag=passer,limit=1]"}]"#,
    );
    run(session, "kill @e[tag=passer]");
    session.step(
        "/kill @e[tag=passenger]",
        &[calcite_protocol::play::chat_command(
            "kill @e[tag=passenger]",
        )],
        PASSING,
    );
    run(session, "tick freeze");
    run(session, "clear @s");
}
