use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play;

use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scattered_scenarios;

const SETTLE: Duration = Duration::from_millis(1500);
const DRIFT: Duration = Duration::from_millis(3500);
const WADE: Duration = Duration::from_millis(6000);

const POOLS: &[&str] = &[
    "gamerule random_tick_speed 0",
    "fill ~3 ~-2 ~3 ~5 ~-1 ~5 minecraft:water",
    "fill ~3 ~ ~3 ~5 ~ ~5 minecraft:glass",
    r#"summon item ~4 ~-1.8 ~4 {Item:{id:"minecraft:stick"}}"#,
    r#"summon item ~4.6 ~-0.9 ~3.4 {Item:{id:"minecraft:feather"},Motion:[0.2,0.0,0.0]}"#,
    "fill ~12 ~-2 ~3 ~14 ~-1 ~5 minecraft:water",
    "fill ~12 ~ ~3 ~14 ~ ~5 minecraft:glass",
    "summon experience_orb ~13 ~-1.7 ~4 {Value:3}",
    "fill ~3 ~-3 ~-7 ~5 ~-1 ~-5 minecraft:water",
    r#"summon pig ~4 ~-3 ~-6 {NoAI:1b,Silent:1b,Air:10s,Health:4f,DeathLootTable:"minecraft:empty"}"#,
    r#"summon pig ~3.5 ~-3 ~-5.5 {NoAI:1b,Silent:1b,Air:10s,Health:4f,DeathLootTable:"minecraft:empty",active_effects:[{id:"minecraft:water_breathing",duration:40,amplifier:0b,show_particles:0b,show_icon:0b,ambient:0b}]}"#,
];
const FLOWS: &[&str] = &[
    "setblock ~-8 ~ ~-8 minecraft:water",
    r#"summon item ~-7.5 ~ ~-7.5 {Item:{id:"minecraft:bone"}}"#,
    r#"summon item ~-10.3 ~ ~-8.2 {Item:{id:"minecraft:string"}}"#,
];

const WADING: &[&str] = &[
    "give @s minecraft:carrot_on_a_stick",
    "fill ~2 ~ ~-2 ~9 ~ ~2 minecraft:stone",
    "fill ~3 ~ ~-1 ~8 ~ ~1 minecraft:smooth_stone_slab[type=bottom,waterlogged=true]",
    "summon pig ~8 ~0.5 ~ {Silent:1b}",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scattered_scenarios(
        (vanilla, None),
        (ours, None),
        "floating",
        &[(OPERATOR, float)],
    )
}

fn float(session: &mut Session) {
    for command in POOLS {
        session.step(
            &format!("/{command}"),
            &[play::chat_command(command)],
            SETTLE,
        );
    }
    for command in FLOWS {
        session.step(
            &format!("/{command}"),
            &[play::chat_command(command)],
            DRIFT,
        );
    }
    for (index, command) in WADING.iter().enumerate() {
        let wait = if index + 1 == WADING.len() {
            WADE
        } else {
            SETTLE
        };
        session.step(&format!("/{command}"), &[play::chat_command(command)], wait);
    }
}
