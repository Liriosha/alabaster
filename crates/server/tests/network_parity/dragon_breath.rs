use std::net::SocketAddr;

use super::commands;
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scattered_scenarios;
use super::waits::STEP;

const FLIGHT_TICKS: u64 = 10;
const LINGER_TICKS: u64 = 30;
const CLOUD: &str = "@e[type=area_effect_cloud,limit=1,sort=nearest]";
const SAVED: &[&str] = &[
    "Pos",
    "Radius",
    "RadiusPerTick",
    "Duration",
    "WaitTime",
    "custom_particle",
    "potion_contents",
    "potion_duration_scale",
    "Owner",
];

const SETUP: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule mob_drops false",
    "tp @s 0.5 -60 12.5 180 0",
    "tick freeze",
];

const TARGET: &str = r#"summon minecraft:pig 3.5 -60 4.5 {NoAI:1b,Silent:1b,Rotation:[0f,0f],Tags:["breathed"],attributes:[{id:"minecraft:max_health",base:100.0d},{id:"minecraft:knockback_resistance",base:1.0d}],Health:100.0f}"#;
const AT_PIG: &str = "summon minecraft:dragon_fireball 2.5 -57.5 4.5 {Motion:[0.0d,-0.5d,0.0d],acceleration_power:0.1d}";
const ALONE: &str = "summon minecraft:dragon_fireball -4.5 -57.5 4.5 {Silent:1b,Motion:[0.0d,-0.5d,0.0d],acceleration_power:0.1d}";

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scattered_scenarios(
        (vanilla, None),
        (ours, None),
        "dragon_breath",
        &[(OPERATOR, breath)],
    )
}

fn run(session: &mut Session, command: &str) {
    commands::run(session, &[command]);
}

fn show(session: &mut Session, selector: &str, keys: &[&str]) {
    for key in keys {
        run(
            session,
            &format!(r#"tellraw @s {{"nbt":"{key}","entity":"{selector}"}}"#),
        );
    }
}

fn step_on_next_sync(session: &mut Session, ticks: u64) {
    commands::step_ticks_on_sync(session, session.transcript.time_syncs + 1, ticks);
}

fn breath(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    for command in SETUP {
        run(session, command);
    }
    commands::synced_command(session, TARGET, STEP);
    commands::synced_command(session, AT_PIG, STEP);
    step_on_next_sync(session, FLIGHT_TICKS);
    show(session, CLOUD, SAVED);
    step_on_next_sync(session, LINGER_TICKS);
    show(session, "@e[tag=breathed,limit=1]", &["Health", "HurtTime"]);
    show(session, CLOUD, &["Radius", "Age"]);
    run(session, "kill @e[type=area_effect_cloud]");
    run(session, "kill @e[tag=breathed]");
    commands::synced_command(session, ALONE, STEP);
    step_on_next_sync(session, FLIGHT_TICKS);
    show(session, CLOUD, &["Pos", "Radius"]);
    run(session, "kill @e[type=area_effect_cloud]");
    step_on_next_sync(session, FLIGHT_TICKS);
    run(session, "tick unfreeze");
}
