use std::net::SocketAddr;
use std::time::Duration;

use calcite_data::Direction;
use calcite_protocol::play;

use super::commands::{self, step_ticks_at_once};
use super::interaction::{MAIN_HAND, Sequence};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scattered_scenarios;
use super::sight::punch;
use super::spawned::type_id;

const SETTLE: Duration = Duration::from_millis(1500);
const CHECK_TICKS: u64 = 102;
const PAINTING: &str = "minecraft:painting";
const SAVED: &[&str] = &[
    "facing",
    "block_pos",
    "variant",
    "Pos",
    "Rotation",
    "CustomName",
];

const SETUP: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamemode survival",
    "tp @s 3.5 -60 7.5 180 0",
    "fill 0 -60 3 8 -58 3 minecraft:stone",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scattered_scenarios(
        (vanilla, None),
        (ours, None),
        "paintings",
        &[(OPERATOR, paint)],
    )
}

fn run(session: &mut Session, command: &str) {
    commands::run(session, &[command]);
}

fn last_painting(session: &Session) -> i32 {
    let kind = type_id(PAINTING);
    session
        .transcript
        .spawned
        .iter()
        .rev()
        .find(|(_, spawned)| *spawned == kind)
        .map_or(-1, |(id, _)| *id)
}

fn holding(session: &mut Session, variant: &str) {
    run(
        session,
        &format!(
            r#"item replace entity @s weapon.mainhand with minecraft:painting[painting/variant="minecraft:{variant}",custom_name="Art"] 4"#
        ),
    );
}

fn show_saved(session: &mut Session) {
    for key in SAVED {
        run(
            session,
            &format!(
                r#"tellraw @s {{"nbt":"{key}","entity":"@e[type=painting,limit=1,sort=nearest]"}}"#
            ),
        );
    }
}

fn paint(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    for command in SETUP {
        run(session, command);
    }
    let clicks = Sequence::default();
    let wall = |pos: [i32; 3]| clicks.click(MAIN_HAND, pos, Direction::South, [0.5, 0.5, 1.0]);
    holding(session, "kebab");
    session.step("hangs a small painting", &[wall([3, -60, 3])], SETTLE);
    show_saved(session);
    session.step("can't hang another over it", &[wall([3, -60, 3])], SETTLE);
    session.step(
        "can't hang one on the floor",
        &[clicks.click(MAIN_HAND, [3, -61, 5], Direction::Up, [0.5, 1.0, 0.5])],
        SETTLE,
    );
    holding(session, "wanderer");
    session.step("hangs a tall painting", &[wall([5, -59, 3])], SETTLE);
    holding(session, "pool");
    session.step("hangs a wide painting", &[wall([1, -58, 3])], SETTLE);
    let wide = last_painting(session);
    show_saved(session);
    session.step(
        "breaks the wide painting",
        &[play::attack(wide), punch()],
        SETTLE,
    );
    run(session, "gamemode creative");
    let tall = last_painting(session);
    session.step(
        "breaks the tall one in creative",
        &[play::attack(tall), punch()],
        SETTLE,
    );
    run(session, "gamemode survival");
    run(session, "kill @e[type=item]");
    unsupported(session);
}

fn unsupported(session: &mut Session) {
    run(session, "tick freeze");
    run(
        session,
        r#"summon minecraft:painting 7 -59 4 {facing:0b,variant:"minecraft:aztec"}"#,
    );
    show_saved(session);
    run(session, "fill 7 -59 3 7 -59 3 minecraft:air");
    step_ticks_at_once(session, CHECK_TICKS);
    run(session, "kill @e[type=item]");
    run(session, "kill @e[type=painting]");
    run(session, "tick unfreeze");
}
