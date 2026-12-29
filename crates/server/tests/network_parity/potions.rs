use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play::{self, MovePlayer};

use super::interaction::{MAIN_HAND, Sequence};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

const STAND: [f64; 3] = [2.5, -60.0, 8.5];
const SETTLE: Duration = Duration::from_millis(1500);
const FLIGHT: Duration = Duration::from_millis(2500);
const DOWN: [f32; 2] = [-90.0, 90.0];
const SCENE: &[&str] = &[
    "tp @s 2.5 -60 8.5 -90 0",
    "gamerule natural_health_regeneration false",
    "gamerule mob_drops false",
    "attribute @s minecraft:knockback_resistance base set 1",
    "summon pig 6.5 -60 8.5 {NoAI:1b,Silent:1b,UUID:[I;7,7,7,7],attributes:[{id:\"minecraft:knockback_resistance\",base:1.0d}]}",
    "item replace entity @s weapon.mainhand with splash_potion[custom_name=\"Bottle\"]",
];
const POTIONS: [(&str, &str, i32); 4] = [
    ("splash_potion", "strong_harming", 11),
    ("splash_potion", "long_swiftness", 12),
    ("splash_potion", "healing", 13),
    (LINGERING, "long_swiftness", 14),
];
const LINGERING: &str = "lingering_potion";

const DOUSING: &[&str] = &[
    "tp @s 2.5 -60 20.5 -90 0",
    "gamerule random_tick_speed 0",
    "setblock 6 -60 20 campfire[lit=true]",
    "setblock 7 -60 20 stone",
    "setblock 7 -59 20 candle[lit=true]",
    "setblock 5 -60 20 stone",
    "setblock 5 -59 20 candle_cake[lit=true]",
    "setblock 6 -60 21 soul_sand",
    "setblock 6 -59 21 soul_fire",
    "tick freeze",
    "summon pig 6.5 -60 18.5 {NoAI:1b,Silent:1b,UUID:[I;8,8,8,8],Fire:600s}",
    "summon splash_potion 6.5 -57 20.5 {UUID:[I;21,21,21,21],Item:{id:\"minecraft:splash_potion\",components:{\"minecraft:potion_contents\":{potion:\"minecraft:water\"}}},Motion:[0.0d,-0.5d,0.0d]}",
];
const DOUSED: &[&str] = &[
    "execute if block 6 -60 20 campfire[lit=false]",
    "execute if block 7 -59 20 candle[lit=false]",
    "execute if block 5 -59 20 candle_cake[lit=false]",
    "execute if block 6 -59 21 air",
    "data get entity @e[type=pig,limit=1] Fire",
    "tick unfreeze",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "potions",
        &[(OPERATOR, splash_potions), (OPERATOR, dousing)],
    )
}

fn command(session: &mut Session, command: &str, quiet: Duration) {
    session.step(
        &format!("/{command}"),
        &[play::chat_command(command)],
        quiet,
    );
}

fn splash_potions(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    for line in SCENE {
        command(session, line, SETTLE);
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
    let hand = Sequence::default();
    session.step(
        "throws a water bottle at its feet",
        &[hand.use_item(MAIN_HAND, DOWN)],
        FLIGHT,
    );
    for (kind, potion, uuid) in POTIONS {
        let name = if kind == LINGERING {
            ",\"minecraft:custom_name\":\"Mist\""
        } else {
            ""
        };
        let item = format!(
            "{{id:\"minecraft:{kind}\",components:{{\"minecraft:potion_contents\":{{potion:\"minecraft:{potion}\"}}{name}}}}}"
        );
        let summon = format!(
            "summon {kind} 4.5 -57 8.5 {{UUID:[I;{uuid},{uuid},{uuid},{uuid}],Item:{item},Motion:[0.0d,-0.5d,0.0d]}}"
        );
        command(session, &summon, FLIGHT);
    }
    command(
        session,
        "data get entity @e[type=area_effect_cloud,limit=1] CustomName",
        SETTLE,
    );
    command(session, "effect clear @s", SETTLE);
    command(session, "kill @e[type=pig]", FLIGHT);
}

fn dousing(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    for line in DOUSING {
        command(session, line, SETTLE);
    }
    command(session, "tick step 20", FLIGHT);
    for line in DOUSED {
        command(session, line, SETTLE);
    }
    command(session, "kill @e[type=pig]", FLIGHT);
}
