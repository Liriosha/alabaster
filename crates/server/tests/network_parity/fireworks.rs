use std::net::SocketAddr;
use std::time::Duration;

use calcite_data::Direction;
use calcite_protocol::play::{self, ItemAction, MovePlayer};

use super::interaction::{MAIN_HAND, Sequence, single};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

const STAND: [f64; 3] = [0.5625, -60.0, 0.5625];
const SETTLE: Duration = Duration::from_millis(1500);
const FLIGHT: Duration = Duration::from_millis(3000);
const FLOOR: [i32; 3] = [0, -61, 3];
const CLICK: [f32; 3] = [0.5625, 1.0, 0.5625];
const UP: [f32; 2] = [0.0, -90.0];
const CROSSBOW: &[&str] = &[
    "item replace entity @s weapon.mainhand with crossbow",
    r#"item replace entity @s weapon.offhand with firework_rocket[fireworks={flight_duration:1}]"#,
];
const SCENE: &[&str] = &[
    "gamerule natural_health_regeneration false",
    "tp @s 0.5625 -60 0.5625 -90 0",
    "fill -6 -61 -8 14 -61 8 stone",
    "fill 6 -56 -4 8 -56 -2 stone",
    "fill 1 -60 6 5 -57 6 stone",
    r#"summon pig 3.5 -60 -0.5 {NoAI:1b,Silent:1b,UUID:[I;1,2,3,4],DeathLootTable:"minecraft:empty"}"#,
    r#"summon pig 5.5 -60 2.5 {NoAI:1b,Silent:1b,UUID:[I;1,2,3,5],DeathLootTable:"minecraft:empty"}"#,
    r#"summon pig 3.5 -60 7.5 {NoAI:1b,Silent:1b,UUID:[I;1,2,3,6],DeathLootTable:"minecraft:empty"}"#,
    r#"summon pig 4.5 -60 -5.5 {NoAI:1b,Silent:1b,UUID:[I;1,2,3,7],DeathLootTable:"minecraft:empty"}"#,
    r#"item replace entity @s weapon.mainhand with firework_rocket[fireworks={flight_duration:1}] 3"#,
    r#"setblock -3 -60 -3 dispenser[facing=up]{Items:[{Slot:0b,id:"minecraft:firework_rocket",count:2,components:{"minecraft:fireworks":{flight_duration:2}}}]}"#,
];
const SHOTS: &[(&str, &str)] = &[
    (
        "a rocket with a star explodes over two pigs, and a wall shields the third",
        r#"summon firework_rocket 3.5 -60 2.5 {LifeTime:12,FireworksItem:{id:"minecraft:firework_rocket",count:1,components:{"minecraft:fireworks":{explosions:[{shape:"star",colors:[I;16711680],has_trail:1b}]}}}}"#,
    ),
    (
        "a rocket shot at an angle hits a pig and explodes with two stars",
        r#"summon firework_rocket 0.5 -59.5 -5.5 {ShotAtAngle:1b,Motion:[0.6d,0.0d,0.0d],LifeTime:40,FireworksItem:{id:"minecraft:firework_rocket",count:1,components:{"minecraft:fireworks":{explosions:[{shape:"large_ball",colors:[I;255]},{shape:"creeper",colors:[I;65280],fade_colors:[I;16777215],has_twinkle:1b}]}}}}"#,
    ),
    (
        "a plain rocket bumps into the ceiling and pops",
        r#"summon firework_rocket 7.5 -60 -2.5 {LifeTime:20}"#,
    ),
    (
        "a silent rocket rises without its launch sound",
        r#"summon firework_rocket -4.5 -60 4.5 {LifeTime:5,Silent:1b}"#,
    ),
    (
        "a dispenser shoots a rocket up",
        "setblock -4 -60 -3 redstone_block",
    ),
    ("shrinks the world border", "worldborder set 24"),
    (
        "a rocket shot at an angle hits the world border and explodes",
        r#"summon firework_rocket 9.5 -59.5 0.5 {ShotAtAngle:1b,Motion:[0.6d,0.0d,0.0d],LifeTime:40,FireworksItem:{id:"minecraft:firework_rocket",count:1,components:{"minecraft:fireworks":{explosions:[{shape:"small_ball",colors:[I;255]}]}}}}"#,
    ),
    ("restores the world border", "worldborder set 59999968"),
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "fireworks",
        &[(OPERATOR, launch)],
    )
}

fn launch(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    for command in SCENE {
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
    for (label, command) in SHOTS {
        session.step(label, &[play::chat_command(command)], FLIGHT);
    }
    let hand = Sequence::default();
    session.step(
        "launches a rocket from the floor",
        &[hand.click(MAIN_HAND, FLOOR, Direction::Up, CLICK)],
        FLIGHT,
    );
    for command in CROSSBOW {
        session.step(
            &format!("/{command}"),
            &[play::chat_command(command)],
            SETTLE,
        );
    }
    session.step(
        "loads the crossbow with the rocket in its other hand",
        &[hand.use_item(MAIN_HAND, UP)],
        SETTLE,
    );
    session.step(
        "lets go of the loaded crossbow",
        &[single(ItemAction::ReleaseUseItem)],
        SETTLE,
    );
    session.step(
        "shoots the rocket straight up",
        &[hand.use_item(MAIN_HAND, UP)],
        FLIGHT,
    );
    session.step(
        "kills the pigs",
        &[play::chat_command("kill @e[type=!player]")],
        SETTLE,
    );
}
