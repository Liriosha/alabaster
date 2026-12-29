use std::net::SocketAddr;
use std::time::Duration;

use calcite_data::Direction;
use calcite_protocol::play::{self, MovePlayer};

use super::commands::{self, step_ticks_at_once};
use super::interaction::{MAIN_HAND, Sequence};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scattered_scenarios;
use super::sight::punch;
use super::spawned::type_id;

const SETTLE: Duration = Duration::from_millis(1500);
const TOP: [f32; 3] = [0.5, 1.0, 0.5];
const CUSHION: &str = "minecraft:cushion";
const CHECK_TICKS: u64 = 101;
const STRIKE_TICKS: u64 = 2;
const SAVED: &[&str] = &["Pos", "Rotation", "color", "block_pos", "CustomName"];

const SETUP: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamemode survival",
    "tp @s 2.5 -60 5.5 170 0",
    "setblock 2 -60 2 minecraft:hopper",
    "setblock 4 -60 2 minecraft:stone",
    r#"item replace entity @s weapon.mainhand with minecraft:red_cushion[custom_name="Seat"] 4"#,
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scattered_scenarios(
        (vanilla, None),
        (ours, None),
        "cushions",
        &[(OPERATOR, cushions)],
    )
}

fn run(session: &mut Session, command: &str) {
    commands::run(session, &[command]);
}

fn last_cushion(session: &Session) -> i32 {
    let kind = type_id(CUSHION);
    session
        .transcript
        .spawned
        .iter()
        .rev()
        .find(|(_, spawned)| *spawned == kind)
        .map(|(id, _)| *id)
        .expect("a cushion was placed")
}

fn show_saved(session: &mut Session) {
    for key in SAVED {
        run(
            session,
            &format!(
                r#"tellraw @s {{"nbt":"{key}","entity":"@e[type=cushion,limit=1,sort=nearest]"}}"#
            ),
        );
    }
}

fn cushions(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    session.transcript.scattered_drops = true;
    for command in SETUP {
        run(session, command);
    }
    let clicks = Sequence::default();
    session.step(
        "places a cushion on the floor",
        &[clicks.click(MAIN_HAND, [2, -61, 4], Direction::Up, TOP)],
        SETTLE,
    );
    let seat = last_cushion(session);
    show_saved(session);
    session.step(
        "can't place another on it",
        &[clicks.click(MAIN_HAND, [2, -61, 4], Direction::Up, TOP)],
        SETTLE,
    );
    session.step(
        "can't place one on a wall",
        &[clicks.click(MAIN_HAND, [4, -60, 2], Direction::South, [0.5, 0.5, 1.0])],
        SETTLE,
    );
    session.step(
        "places one on a hopper",
        &[clicks.click(MAIN_HAND, [2, -60, 2], Direction::Up, TOP)],
        SETTLE,
    );
    session.step(
        "places one on stone",
        &[clicks.click(MAIN_HAND, [4, -60, 2], Direction::Up, TOP)],
        SETTLE,
    );
    let sit = play::interact(&play::InteractRequest {
        entity: seat,
        hand: 0,
        location: [0.0, 0.2, 0.0],
        secondary: false,
    });
    session.step("sits on the cushion", &[sit], SETTLE);
    session.step("gets up", &[play::player_input(true)], SETTLE);
    session.step("stands", &[play::player_input(false)], SETTLE);
    session.step("breaks the cushion", &[play::attack(seat), punch()], SETTLE);
    run(
        session,
        r#"tellraw @s {"nbt":"Item","entity":"@e[type=item,limit=1]"}"#,
    );
    run(session, "setblock 4 -60 2 minecraft:air");
    run(session, "kill @e[type=cushion]");
    run(session, "kill @e[type=item]");
    struck(session);
}

fn struck(session: &mut Session) {
    for command in [
        "gamerule entity_drops false",
        "difficulty easy",
        "fill 6 -60 6 8 -60 8 minecraft:stone",
        "tick freeze",
    ] {
        run(session, command);
    }
    run(
        session,
        r#"summon minecraft:cushion 7.5 -60 7.5 {block_pos:[I;7,-60,7],color:"blue"}"#,
    );
    run(session, "setblock 7 -60 7 minecraft:lava");
    run(
        session,
        r#"summon minecraft:cushion 12.5 -60 2.5 {block_pos:[I;12,-60,2]}"#,
    );
    run(session, "gamemode adventure");
    run(
        session,
        "damage @e[type=cushion,limit=1,sort=furthest] 1 minecraft:player_attack by @s",
    );
    run(session, "gamemode survival");
    run(
        session,
        "execute if entity @e[type=cushion,limit=1,sort=furthest] run tellraw @s \"kept\"",
    );
    step_ticks_at_once(session, CHECK_TICKS);
    run(
        session,
        "execute unless entity @e[type=cushion,x=7.5,y=-60,z=7.5,distance=..0.5] run tellraw @s \"burnt\"",
    );
    run(session, "summon minecraft:lightning_bolt 12.5 -60 2.5");
    step_ticks_at_once(session, STRIKE_TICKS);
    run(session, "kill @e[type=lightning_bolt]");
    run(
        session,
        "execute unless entity @e[type=cushion] run tellraw @s \"struck\"",
    );
    run(session, "tick unfreeze");
    run(session, "tp @s 2.5 -60 5.5");
    let stand = MovePlayer {
        position: Some([2.5, -60.0, 5.5]),
        rotation: None,
        on_ground: true,
        horizontal_collision: false,
    };
    session.step("stands still, since the player left hovering by getting up falls and snaps back once per server tick, frozen or not, so its saved motion would follow the clock", &[play::move_player(&stand), play::client_tick_end()], SETTLE);
}
