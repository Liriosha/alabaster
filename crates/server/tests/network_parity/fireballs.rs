use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play;

use super::commands;
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scattered_scenarios;

const FLIGHT: Duration = Duration::from_millis(2500);
const FIRE_TICK_PASSES: Duration = Duration::from_millis(3000);

const SETUP: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule mob_drops false",
    "tp @s 0.5 -60 14.5 180 0",
    "fill 4 -60 -1 4 -58 9 minecraft:stone",
    "setblock -1 -60 0 minecraft:stone",
];

const TRIPWIRE: &[&str] = &[
    "setblock 2 -60 4 minecraft:stone",
    "setblock 2 -60 8 minecraft:stone",
    "setblock 2 -60 5 minecraft:tripwire_hook[facing=south,attached=true]",
    "setblock 2 -60 7 minecraft:tripwire_hook[facing=north,attached=true]",
    "setblock 2 -60 6 minecraft:tripwire[attached=true,north=true,south=true]",
];

const SCORCHED: &str = "summon minecraft:pig 3.5 -60 4.5 {NoAI:1b,Silent:1b,Tags:[\"scorched\"],attributes:[{id:\"minecraft:max_health\",base:100.0d}],Health:100.0f}";

const THORNY_CHEST: &str = r#"equipment:{chest:{id:"minecraft:iron_chestplate",count:1,components:{"minecraft:enchantments":{"minecraft:thorns":7}}}}"#;
const OWNERS: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule mob_drops false",
    "gamerule mob_griefing false",
    "tp @s 100.5 -60 -6.5 0 0",
    "tick freeze",
    "summon blaze 96.5 -55 -12.5 {NoAI:1b,Silent:1b,Invulnerable:1b,UUID:[I;9,1,1,1]}",
    "summon ghast 108.5 -50 -16.5 {NoAI:1b,Silent:1b,Invulnerable:1b,UUID:[I;9,1,1,2]}",
    "summon llama 92.5 -60 -12.5 {NoAI:1b,Silent:1b,Invulnerable:1b,UUID:[I;9,1,1,3]}",
    "summon breeze 88.5 -60 -12.5 {NoAI:1b,Silent:1b,Invulnerable:1b,UUID:[I;9,1,1,4]}",
];
const SHOTS: &[&str] = &[
    "summon small_fireball 101.5 -59.5 0.5 {Motion:[0.1d,0d,0d],acceleration_power:0.1d,Owner:[I;9,1,1,1]}",
    "summon fireball 101.5 -59.5 4.5 {Motion:[0.1d,0d,0d],acceleration_power:0.1d,ExplosionPower:1b,Owner:[I;9,1,1,2]}",
    "summon llama_spit 101.5 -59.5 8.5 {Motion:[0.6d,0.1d,0d],Owner:[I;9,1,1,3]}",
    "summon wind_charge 101.5 -59.5 12.5 {Motion:[0.1d,0d,0d],acceleration_power:0.1d,Owner:[I;9,1,1,4]}",
];
const PAIRING: &[&str] = &[
    "gamerule random_tick_speed 0",
    "tp @s 200.5 -60 0.5 -90 0",
    "tick freeze",
    "summon arrow 203.5 -58.5 0.5 {NoGravity:1b,UUID:[I;9,1,2,1],Owner:[I;9,1,2,2]}",
    "summon armor_stand 203.5 -60 2.5 {UUID:[I;9,1,2,2]}",
    "tp @s 300.5 -60 0.5 -90 0",
    "tp @s 200.5 -60 0.5 -90 0",
    "kill @e[type=armor_stand,distance=..10]",
    "tp @s 300.5 -60 0.5 -90 0",
    "tp @s 200.5 -60 0.5 -90 0",
    "kill @e[type=arrow,distance=..10]",
    "tick unfreeze",
];
const STRUCK: [&str; 4] = ["small", "large", "spat", "blown"];
const FLIGHT_TICKS: u64 = 12;

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scattered_scenarios(
        (vanilla, None),
        (ours, None),
        "fireballs",
        &[
            (OPERATOR, fireballs),
            (OPERATOR, thorns),
            (OPERATOR, pairing),
        ],
    )
}

fn pairing(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    commands::run(session, PAIRING);
}

fn thorns(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    session.transcript.attributes_last = true;
    commands::run(session, OWNERS);
    for (row, tag) in STRUCK.iter().enumerate() {
        let z = row * 4;
        commands::run(session, &[format!("summon pig 103.5 -60 {z}.5 {{NoAI:1b,Silent:1b,Tags:[\"{tag}\"],attributes:[{{id:\"minecraft:max_health\",base:100.0d}}],Health:100.0f,{THORNY_CHEST}}}").as_str()]);
    }
    commands::step_ticks_at_once(session, 1);
    let summoned = commands::synced_command(session, SHOTS[0], FLIGHT);
    for shot in &SHOTS[1..] {
        commands::command_in_phase(session, summoned, shot, FLIGHT);
    }
    commands::step_ticks_in_phase(session, summoned, FLIGHT_TICKS);
    for tag in STRUCK {
        commands::run(session, &[format!(r#"data get entity @e[tag={tag},limit=1] equipment.chest.components."minecraft:damage""#).as_str()]);
        commands::run(
            session,
            &[format!("data get entity @e[tag={tag},limit=1] Health").as_str()],
        );
    }
    commands::run(
        session,
        &[
            "tick unfreeze",
            "kill @e[type=!player,x=80,y=-64,z=-20,dx=40,dy=30,dz=40]",
        ],
    );
    session.step("waits for the bodies", &[], FLIGHT);
}

fn run(session: &mut Session, command: &str, quiet: Duration) {
    session.step(
        &format!("/{command}"),
        &[play::chat_command(command)],
        quiet,
    );
}

fn fireballs(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    for command in SETUP {
        run(session, command, super::waits::STEP);
    }
    run(
        session,
        "summon minecraft:small_fireball 1.5 -59.5 0.5 {Motion:[0.1d,0d,0d],acceleration_power:0.1d}",
        FLIGHT,
    );
    snuff(session, "3 -60 0");
    run(session, SCORCHED, super::waits::STEP);
    run(
        session,
        "summon minecraft:small_fireball 1.5 -59.5 4.5 {Motion:[0.1d,0d,0d],acceleration_power:0.1d}",
        FLIGHT,
    );
    run(
        session,
        r#"tellraw @s [{"nbt":"Health","entity":"@e[tag=scorched,limit=1]"},{"nbt":"Fire","entity":"@e[tag=scorched,limit=1]"}]"#,
        super::waits::STEP,
    );
    run(session, "kill @e[tag=scorched]", FLIGHT);
    run(session, "gamerule mob_griefing false", super::waits::STEP);
    run(
        session,
        "summon minecraft:fireball 1.5 -59.5 8.5 {Motion:[0.1d,0d,0d],acceleration_power:0.1d,ExplosionPower:1b}",
        FLIGHT,
    );
    run(session, "gamerule mob_griefing true", super::waits::STEP);
    run(
        session,
        r#"setblock -3 -60 0 minecraft:dispenser[facing=east]{Items:[{Slot:0b,id:"minecraft:fire_charge",count:1}]}"#,
        super::waits::STEP,
    );
    run(
        session,
        "setblock -3 -59 0 minecraft:redstone_block",
        FLIGHT,
    );
    snuff(session, "-2 -60 0");
    for command in TRIPWIRE {
        run(session, command, super::waits::STEP);
    }
    run(
        session,
        "summon minecraft:small_fireball 0.5 -59.9 6.5 {Motion:[0.1d,0d,0d],acceleration_power:0.1d}",
        FLIGHT,
    );
    snuff(session, "3 -60 6");
}

fn snuff(session: &mut Session, at: &str) {
    run(
        session,
        &format!("execute if block {at} minecraft:fire run tellraw @s \"fire\""),
        super::waits::STEP,
    );
    run(
        session,
        &format!("setblock {at} minecraft:air"),
        FIRE_TICK_PASSES,
    );
}
