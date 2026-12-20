use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play;

use super::commands::{run, step_ticks_at_once};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

const SETTLE: Duration = Duration::from_millis(1500);
const STRIKE_TICKS: u64 = 1;
const WAKE_TICKS: u64 = 1;

const SETUP: &[&str] = &[
    "tp @s 0.5 -60 0.5 -90 0",
    "gamerule fire_spread_radius_around_player 0",
    "gamerule mob_griefing true",
    "difficulty easy",
    "setblock 4 -60 0 minecraft:red_bed[part=foot,facing=east]",
    "setblock 5 -60 0 minecraft:red_bed[part=head,facing=east]",
];
const SLEEPERS: &[&str] = &[
    r#"summon villager 5.5 -59.4375 0.5 {NoAI:1b,Silent:1b,Tags:["sleeper"],sleeping_pos:[I;5,-60,0]}"#,
    r#"summon villager 8.5 -60 0.5 {NoAI:1b,Silent:1b,Tags:["bedless"],sleeping_pos:[I;8,-60,0]}"#,
];
const WAKES: &[&str] = &[
    "execute as @e[tag=bedless] run data get entity @s sleeping_pos",
    "execute as @e[tag=sleeper] run data get entity @s sleeping_pos",
    "damage @e[tag=sleeper,limit=1] 1 minecraft:magic",
    "execute as @e[tag=sleeper] run data get entity @s Pos",
    "execute as @e[tag=sleeper] run data get entity @s sleeping_pos",
];
const VICTIM: &str = r#"summon villager 1.5 -60 3.5 {NoAI:1b,Silent:1b,Tags:["victim"]}"#;
const HURTS: &[&str] = &[
    "damage @e[tag=victim,limit=1] 1 minecraft:player_attack by @s",
    "damage @e[tag=victim,limit=1] 1 minecraft:magic",
    "execute as @e[tag=victim] run data get entity @s Gossips",
];
const EATER: &str = r#"summon villager 0.5 -60 6.5 {NoAI:1b,Silent:1b,Tags:["eater"],VillagerData:{profession:"minecraft:farmer"}}"#;
const LOOT: &[&str] = &[
    r#"summon item 0.5 -60 6.5 {Item:{id:"minecraft:bread",count:3}}"#,
    r#"summon item 0.5 -60 6.5 {Item:{id:"minecraft:wheat_seeds",count:5}}"#,
    r#"summon item 0.5 -60 6.5 {Item:{id:"minecraft:stone",count:1}}"#,
];
const STRUCK_BED: &[&str] = &[
    "setblock 29 -60 30 red_bed[facing=east,part=foot,occupied=true]",
    "setblock 30 -60 30 red_bed[facing=east,part=head,occupied=true]",
];
const STRUCK: &str = r#"summon villager 30.5 -60 30.5 {NoAI:1b,Silent:1b,Tags:["struck"],CustomName:"Zap",sleeping_pos:[I;30,-60,30]}"#;
const BYSTANDER: &str = r#"summon villager 10.5 -60 -18.5 {NoAI:1b,Silent:1b,Tags:["bystander"]}"#;
const SURGE_TICKS: u64 = 40;

fn wait(session: &mut Session, command: &str) {
    session.step(
        &format!("/{command}"),
        &[play::chat_command(command)],
        SETTLE,
    );
}

fn village(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    session.transcript.scattered_drops = true;
    session.transcript.mask_mob_heads = true;
    run(session, SETUP);
    for command in SLEEPERS {
        wait(session, command);
    }
    run(session, WAKES);
    wait(session, VICTIM);
    run(session, HURTS);
    run(session, &["kill @e[tag=victim]"]);
    wait(session, EATER);
    for command in LOOT {
        wait(session, command);
    }
    run(
        session,
        &["execute as @e[tag=eater] run data get entity @s Inventory"],
    );
    run(session, STRUCK_BED);
    wait(session, STRUCK);
    run(
        session,
        &[
            "tick freeze",
            "summon minecraft:lightning_bolt 30.5 -60 30.5",
        ],
    );
    step_ticks_at_once(session, STRIKE_TICKS);
    run(session, &["kill @e[type=lightning_bolt]"]);
    step_ticks_at_once(session, WAKE_TICKS);
    run(
        session,
        &[
            "execute if entity @e[type=witch] run tellraw @s \"witch\"",
            "data get entity @e[type=witch,limit=1] sleeping_pos",
            "gamerule mob_drops false",
            "kill @e[type=witch]",
            "fill 29 -60 30 30 -60 30 air",
        ],
    );
    run(session, &["tick unfreeze"]);
    wait(session, BYSTANDER);
    run(
        session,
        &[
            "tick freeze",
            "summon minecraft:lightning_bolt 10.5 -60 -10.5",
        ],
    );
    step_ticks_at_once(session, SURGE_TICKS);
    run(
        session,
        &[
            "tick unfreeze",
            "advancement revoke @s only minecraft:adventure/lightning_rod_with_villager_no_fire",
        ],
    );
}

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "villager-life",
        &[(OPERATOR, village)],
    )
}
