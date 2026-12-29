use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play::{self, MovePlayer};

use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

const STAND: [f64; 3] = [0.5625, -60.0, 0.5625];
const SETTLE: Duration = Duration::from_millis(1500);
const STORM: Duration = Duration::from_millis(6000);
const STRIKE: Duration = Duration::from_millis(3000);
const DESERT_ROWS: i32 = 8;
const DESERT_ROW: i32 = 30;
const DESERT_EDGE: i32 = -112;
const SCENE: &[&str] = &[
    "gamerule natural_health_regeneration false",
    "gamerule fire_spread_radius_around_player 0",
    "difficulty easy",
    "tp @s 0.5625 -60 0.5625 -90 0",
    "fill -6 -61 -8 14 -61 8 stone",
    "fill 3 -58 -7 7 -58 -5 stone",
    "setblock 9 -60 -3 waxed_lightning_rod",
    r#"summon cow 6.5 -60 2.5 {NoAI:1b,Silent:1b,Health:5.0f,DeathLootTable:"minecraft:empty"}"#,
    r#"summon cow 6.5 -60 5.5 {NoAI:1b,Silent:1b,Health:5.0f,DeathLootTable:"minecraft:empty"}"#,
    r#"summon cow 5.5 -60 -6.5 {NoAI:1b,Silent:1b,Health:5.0f,DeathLootTable:"minecraft:empty"}"#,
];
const CALM: &[(&str, &str)] = &[(
    "a channeling trident hits a cow under a clear sky",
    r#"summon trident 3.5 -59.5 5.5 {Motion:[1.0d,0.0d,0.0d],item:{id:"minecraft:trident",count:1,components:{"minecraft:enchantments":{"minecraft:channeling":1}}}}"#,
)];
const STORMY: &[(&str, &str)] = &[
    (
        "a channeling trident brings lightning down on a cow",
        r#"summon trident 3.5 -59.5 2.5 {Motion:[1.0d,0.0d,0.0d],item:{id:"minecraft:trident",count:1,components:{"minecraft:enchantments":{"minecraft:channeling":1}}}}"#,
    ),
    (
        "a channeling trident hits a cow under a roof",
        r#"summon trident 2.5 -59.5 -6.5 {Motion:[1.0d,0.0d,0.0d],item:{id:"minecraft:trident",count:1,components:{"minecraft:enchantments":{"minecraft:channeling":1}}}}"#,
    ),
    ("clears the tridents away", "kill @e[type=trident]"),
    (
        "a channeling trident hits the lightning rod",
        r#"summon trident 9.5 -57.5 -2.5 {Motion:[0.0d,-1.0d,0.0d],item:{id:"minecraft:trident",count:1,components:{"minecraft:enchantments":{"minecraft:channeling":1}}}}"#,
    ),
    ("clears the tridents away again", "kill @e[type=trident]"),
    (
        "a plain trident hits the lightning rod",
        r#"summon trident 9.5 -57.5 -2.5 {Motion:[0.0d,-1.0d,0.0d]}"#,
    ),
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "channeling",
        &[(OPERATOR, channel)],
    )
}

fn desert_rows() -> Vec<String> {
    (0..DESERT_ROWS)
        .map(|row| {
            let from = DESERT_EDGE + row * DESERT_ROW;
            let to = from + DESERT_ROW - 1;
            format!(
                "fillbiome {DESERT_EDGE} -60 {from} {} -57 {to} minecraft:desert",
                DESERT_EDGE + DESERT_ROWS * DESERT_ROW - 1
            )
        })
        .collect()
}

fn channel(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    for command in desert_rows()
        .iter()
        .map(String::as_str)
        .chain(SCENE.iter().copied())
    {
        session.step(
            &format!("/{command}"),
            &[play::chat_command(command)],
            SETTLE,
        );
    }
    let stand = MovePlayer {
        position: Some(STAND),
        rotation: None,
        on_ground: true,
        horizontal_collision: false,
    };
    session.step(
        "stands still",
        &[play::move_player(&stand), play::client_tick_end()],
        SETTLE,
    );
    for (label, command) in CALM {
        session.step(label, &[play::chat_command(command)], STRIKE);
    }
    session.step(
        "clears the trident away",
        &[play::chat_command("kill @e[type=trident]")],
        SETTLE,
    );
    session.step(
        "brings a storm",
        &[play::chat_command("weather thunder")],
        STORM,
    );
    for (label, command) in STORMY {
        session.step(label, &[play::chat_command(command)], STRIKE);
    }
    session.step(
        "clears the sky and the tridents",
        &[
            play::chat_command("weather clear"),
            play::chat_command("kill @e[type=!player]"),
        ],
        SETTLE,
    );
}
