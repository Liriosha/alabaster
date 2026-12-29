use std::net::SocketAddr;
use std::time::Duration;

use calcite_data::entity_data_ids::CAMEL_LAST_POSE_CHANGE_TICK;
use calcite_protocol::play;

use super::commands::{run, step_ticks, step_ticks_at_once};
use super::join::Session;
use super::mobs::use_on;
use super::players::OPERATOR;
use super::scenario::compare_scattered_scenarios;
use super::spawned::last_spawned;

pub const GROUP: &str = "quad-leashes";

const SETTLE: Duration = Duration::from_millis(1500);
const HAPPY_GHAST: &str = "minecraft:happy_ghast";
const SYNC_TICKS: u64 = 3;
const PULL_TICKS: u64 = 3;
const DEATH_TICKS: u64 = 22;
const FADE_TICKS: u64 = 6;

const SETUP: &[&str] = &[
    "tp @s 0.5 -60 0.5 0 0",
    "gamemode survival",
    "gamerule mob_drops false",
    "fill 2 -61 4 12 -61 12 minecraft:stone",
    "give @s minecraft:lead 4",
    "tick freeze",
];
const HOLDERS: &[&str] = &[
    r#"summon happy_ghast 0.5 -60 8.5 {NoAI:1b,Silent:1b,UUID:[I;7,16,2,1],Tags:["holder"]}"#,
    r#"summon ghast -20.5 -60 8.5 {NoAI:1b,Silent:1b,UUID:[I;7,16,2,2],Tags:["ghast"]}"#,
];

enum Tie {
    Summoned {
        away: &'static str,
    },
    Handed {
        kind: &'static str,
        stand: &'static str,
    },
}

struct Leashee {
    summon: &'static str,
    tag: &'static str,
    tie: Tie,
}

const LEASHEES: &[Leashee] = &[
    Leashee {
        summon: r#"summon oak_boat 0.5 -60 12.5 {UUID:[I;7,16,4,1],leash:{UUID:[I;7,16,2,1]},Tags:["boat"]}"#,
        tag: "boat",
        tie: Tie::Summoned {
            away: "0.5 -60 17.5",
        },
    },
    Leashee {
        summon: r#"summon camel 8.5 -60 8.5 {NoAI:1b,Silent:1b,UUID:[I;7,16,4,2],Tags:["camel"]}"#,
        tag: "camel",
        tie: Tie::Handed {
            kind: "minecraft:camel",
            stand: "5.5 -60 4.5",
        },
    },
    Leashee {
        summon: r#"summon sniffer 0.5 -60 -2.5 {NoAI:1b,Silent:1b,UUID:[I;7,16,4,3],Rotation:[45f,0f],Tags:["sniffer"]}"#,
        tag: "sniffer",
        tie: Tie::Handed {
            kind: "minecraft:sniffer",
            stand: "0.5 -60 2.0",
        },
    },
    Leashee {
        summon: r#"summon pig -3.5 -60 8.5 {NoAI:1b,Silent:1b,UUID:[I;7,16,4,4],leash:{UUID:[I;7,16,2,1]},Tags:["pig"]}"#,
        tag: "pig",
        tie: Tie::Summoned {
            away: "-7.5 -60 8.5",
        },
    },
    Leashee {
        summon: r#"summon oak_boat -20.5 -60 12.5 {UUID:[I;7,16,4,5],leash:{UUID:[I;7,16,2,2]},Tags:["ghast_boat"]}"#,
        tag: "ghast_boat",
        tie: Tie::Summoned {
            away: "-20.5 -60 17.5 30 0",
        },
    },
    Leashee {
        summon: r#"summon happy_ghast 7.5 -60 8.5 {NoAI:1b,Silent:1b,UUID:[I;7,16,4,6],leash:{UUID:[I;7,16,2,1]},Tags:["ghast_leashee"]}"#,
        tag: "ghast_leashee",
        tie: Tie::Summoned {
            away: "14.5 -60 8.5",
        },
    },
];
const HOME: &str = "tp @s 0.5 -60 0.5";
const LED: &str =
    r#"summon happy_ghast 0.5 -60 -10.5 {NoAI:1b,Silent:1b,UUID:[I;7,16,4,7],Tags:["led"]}"#;
const PULLS: &[&str] = &["tp @s 0.5 -60 -24.5", "tp @s 0.5 -60 -30.5"];
const CLEANUP: &[&str] = &[
    "kill @e[type=item]",
    "tp @s 0.5 -60 0.5",
    "kill @e[type=!player]",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scattered_scenarios((vanilla, None), (ours, None), GROUP, &[(OPERATOR, tether)])
}

fn tether(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    run(session, SETUP);
    for holder in HOLDERS {
        run(session, &[holder]);
        settle(session);
    }
    let holder = last_spawned(session, HAPPY_GHAST);
    session.transcript.masked_data = Some(CAMEL_LAST_POSE_CHANGE_TICK);
    for leashee in LEASHEES {
        pull(session, leashee, holder);
    }
    session.transcript.masked_data = None;
    lead(session);
    run(session, CLEANUP);
    step_ticks(session, 1);
}

fn settle(session: &mut Session) {
    step_ticks_at_once(session, SYNC_TICKS);
    session.step("lets the trackers catch up", &[], SETTLE);
}

fn pull(session: &mut Session, leashee: &Leashee, holder: i32) {
    let Leashee { summon, tag, tie } = leashee;
    run(session, &[summon]);
    settle(session);
    match tie {
        Tie::Summoned { away } => run(session, &[&format!("tp @e[tag={tag},limit=1] {away}")]),
        Tie::Handed { kind, stand } => {
            run(session, &[&format!("tp @s {stand}")]);
            let tied = last_spawned(session, kind);
            session.step("leashes it", &[use_on(tied)], SETTLE);
            session.step("hands it to the happy ghast", &[hand_over(holder)], SETTLE);
            session.step("stands up", &[play::player_input(false)], SETTLE);
            run(session, &[HOME]);
        }
    }
    step_ticks(session, PULL_TICKS);
    for key in ["Motion", "Rotation", "Pos", "leash", "home_radius"] {
        run(
            session,
            &[&format!(
                r#"tellraw @s {{"nbt":"{key}","entity":"@e[tag={tag},limit=1]"}}"#
            )],
        );
    }
    run(session, &[&format!("kill @e[tag={tag}]")]);
    step_ticks(session, DEATH_TICKS);
    run(session, &["kill @e[type=item]"]);
    step_ticks(session, FADE_TICKS);
}

fn hand_over(target: i32) -> Vec<u8> {
    play::interact(&play::InteractRequest {
        entity: target,
        hand: 0,
        location: [0.0, 0.5, 0.0],
        secondary: true,
    })
}

fn lead(session: &mut Session) {
    run(session, &[LED, "tp @s 0.5 -60 -6.5"]);
    settle(session);
    let led = last_spawned(session, HAPPY_GHAST);
    session.step("leashes a happy ghast", &[use_on(led)], SETTLE);
    for command in PULLS {
        run(session, &[command]);
        step_ticks(session, PULL_TICKS);
        for key in ["Motion", "leash", "home_radius", "home_pos"] {
            run(
                session,
                &[&format!(
                    r#"tellraw @s {{"nbt":"{key}","entity":"@e[tag=led,limit=1]"}}"#
                )],
            );
        }
    }
}
