use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play;

use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scattered_scenarios;

const SET: Duration = Duration::from_millis(300);
const SETTLE: Duration = Duration::from_millis(1500);
const BURN: Duration = Duration::from_millis(4000);
const FREEZE: Duration = Duration::from_millis(9500);
const TILTING: Duration = Duration::from_millis(2500);
const UNTILTING: Duration = Duration::from_millis(6500);

const HAZARDS: &[&str] = &[
    "setblock ~4 ~-1 ~4 minecraft:lava",
    r#"summon item ~4 ~0.5 ~4 {Item:{id:"minecraft:stick"}}"#,
    "setblock ~-4 ~-1 ~-4 minecraft:soul_sand",
    "setblock ~-4 ~ ~-4 minecraft:soul_fire",
    r#"summon pig ~-4 ~ ~-4 {NoAI:1b,Silent:1b,Health:7f,DeathLootTable:"minecraft:empty"}"#,
    "setblock ~8 ~-1 ~-4 minecraft:water",
    r#"summon pig ~8 ~-1 ~-4 {NoAI:1b,Silent:1b,Fire:100s,active_effects:[{id:"minecraft:water_breathing",duration:-1,amplifier:0b,show_particles:0b,show_icon:0b,ambient:0b}]}"#,
    "setblock ~-8 ~-1 ~8 minecraft:magma_block",
    r#"summon pig ~-8 ~ ~8 {NoAI:1b,Silent:1b,OnGround:1b,Health:3f,DeathLootTable:"minecraft:empty"}"#,
    "setblock ~10 ~-1 ~10 minecraft:sand",
    "setblock ~10 ~ ~10 minecraft:cactus",
    r#"summon item ~9.4 ~ ~10 {Item:{id:"minecraft:bone"}}"#,
    r#"summon pig ~10.92 ~ ~10 {NoAI:1b,Silent:1b,Health:2f,DeathLootTable:"minecraft:empty"}"#,
    "setblock ~-10 ~ ~-10 minecraft:campfire",
    r#"summon pig ~-10 ~ ~-10 {NoAI:1b,Silent:1b,OnGround:1b,Health:3f,DeathLootTable:"minecraft:empty"}"#,
];
const WEBS: &[&str] = &[
    "setblock ~-6 ~1 ~10 minecraft:cobweb",
    r#"summon item ~-6 ~3 ~10 {Item:{id:"minecraft:feather"}}"#,
    "setblock ~-8 ~1 ~12 minecraft:cobweb",
    "summon falling_block ~-8 ~3 ~12 {BlockState:{Name:\"minecraft:gravel\"},Time:1}",
    "setblock ~12 ~1 ~-6 minecraft:honey_block",
    "setblock ~12 ~2 ~-6 minecraft:honey_block",
    r#"summon item ~12 ~4 ~-5.42 {Item:{id:"minecraft:string"}}"#,
];
const SNOW: &[&str] = &[
    "setblock ~6 ~ ~-10 minecraft:powder_snow",
    "setblock ~6 ~1 ~-10 minecraft:powder_snow",
    r#"summon pig ~6 ~ ~-10 {NoAI:1b,Silent:1b,Health:4f,DeathLootTable:"minecraft:empty"}"#,
    "setblock ~-12 ~ ~2 minecraft:powder_snow",
    r#"summon item ~-12 ~2 ~2 {Item:{id:"minecraft:snowball"}}"#,
];
const PLATES: &[&str] = &[
    "setblock ~-2 ~ ~12 minecraft:oak_pressure_plate",
    r#"summon item ~-2 ~0.5 ~12 {Item:{id:"minecraft:stick"},Tags:["oak"]}"#,
    "setblock ~0 ~ ~12 minecraft:stone_pressure_plate",
    r#"summon item ~ ~0.5 ~12 {Item:{id:"minecraft:bone"},Tags:["pressing"]}"#,
    "setblock ~2 ~ ~12 minecraft:stone_pressure_plate",
    r#"summon pig ~2 ~ ~12 {NoAI:1b,Silent:1b,Tags:["mob"],DeathLootTable:"minecraft:empty"}"#,
    "setblock ~4 ~ ~12 minecraft:light_weighted_pressure_plate",
    r#"summon item ~3.8 ~0.5 ~11.8 {Item:{id:"minecraft:stick"},Tags:["weighted"]}"#,
    r#"summon item ~4 ~0.5 ~12 {Item:{id:"minecraft:bone"},Tags:["weighted"]}"#,
    r#"summon item ~4.2 ~0.5 ~12.2 {Item:{id:"minecraft:feather"},Tags:["weighted"]}"#,
    "setblock ~ ~ ~-15 minecraft:stone",
    "setblock ~ ~ ~-11 minecraft:stone",
    "setblock ~ ~ ~-14 minecraft:tripwire_hook[facing=south]",
    "setblock ~ ~ ~-12 minecraft:tripwire_hook[facing=north]",
    "setblock ~ ~ ~-13 minecraft:tripwire",
    r#"summon item ~ ~0.5 ~-13 {Item:{id:"minecraft:string"},Tags:["wire"]}"#,
];
const DRIPLEAF: &[&str] = &[
    "setblock ~-14 ~ ~-6 minecraft:big_dripleaf",
    r#"summon item ~-14 ~1.2 ~-6 {Item:{id:"minecraft:feather"},Tags:["leaf"]}"#,
];
const RELEASING: &[&str] = &[
    "kill @e[tag=oak]",
    "kill @e[tag=mob]",
    "kill @e[tag=weighted,limit=1]",
    "kill @e[tag=weighted]",
    "kill @e[tag=wire]",
];
const WADING: &[&str] = &[
    "effect give @s minecraft:water_breathing infinite 0 true",
    "fill ~2 ~-2 ~-12 ~2 ~-1 ~-12 minecraft:water",
    "tp @s ~2 ~-2 ~-12",
    "tp @s ~-2 ~2 ~12",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scattered_scenarios(
        (vanilla, None),
        (ours, None),
        "insides",
        &[(OPERATOR, inside)],
    )
}

fn inside(session: &mut Session) {
    session.step(
        "/gamerule random_tick_speed 0",
        &[play::chat_command("gamerule random_tick_speed 0")],
        SETTLE,
    );
    run(session, HAZARDS, BURN);
    run(session, WEBS, BURN);
    run(session, SNOW, FREEZE);
    run(session, PLATES, SETTLE);
    for command in RELEASING {
        session.step(&format!("/{command}"), &[play::chat_command(command)], BURN);
    }
    run(session, WADING, SETTLE);
    run(session, DRIPLEAF, TILTING);
    session.step(
        "/kill @e[tag=leaf]",
        &[play::chat_command("kill @e[tag=leaf]")],
        UNTILTING,
    );
}

fn run(session: &mut Session, commands: &[&str], wait: Duration) {
    for (index, command) in commands.iter().enumerate() {
        let pause = if index + 1 == commands.len() || command.starts_with("summon") {
            wait
        } else {
            SET
        };
        session.step(
            &format!("/{command}"),
            &[play::chat_command(command)],
            pause,
        );
    }
}
