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
const ITEM_FRAME: &str = "minecraft:item_frame";
const GLOW_ITEM_FRAME: &str = "minecraft:glow_item_frame";
const SAVED: &[&str] = &[
    "Item",
    "ItemRotation",
    "ItemDropChance",
    "Facing",
    "Fixed",
    "Invisible",
    "block_pos",
    "Pos",
    "Rotation",
    "CustomName",
];

const SETUP: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamemode survival",
    "tp @s 3.5 -60 7.5 180 0",
    "fill 1 -60 3 7 -59 3 minecraft:stone",
    "setblock 3 -60 2 minecraft:comparator[facing=south]",
    "setblock 3 -60 1 minecraft:redstone_lamp",
    "item replace entity @s weapon.mainhand with minecraft:item_frame 4",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scattered_scenarios(
        (vanilla, None),
        (ours, None),
        "item_frames",
        &[(OPERATOR, frame)],
    )
}

fn run(session: &mut Session, command: &str) {
    commands::run(session, &[command]);
}

pub(super) fn last_of(session: &Session, name: &str) -> i32 {
    let kind = type_id(name);
    session
        .transcript
        .spawned
        .iter()
        .rev()
        .find(|(_, spawned)| *spawned == kind)
        .map(|(id, _)| *id)
        .expect("the entity was spawned")
}

fn use_on(target: i32) -> Vec<u8> {
    play::interact(&play::InteractRequest {
        entity: target,
        hand: 0,
        location: [0.0, 0.0, 0.0],
        secondary: false,
    })
}

fn show_saved(session: &mut Session, selector: &str) {
    for key in SAVED {
        run(
            session,
            &format!(r#"tellraw @s {{"nbt":"{key}","entity":"{selector}"}}"#),
        );
    }
}

fn frame(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    for command in SETUP {
        run(session, command);
    }
    let clicks = Sequence::default();
    session.step(
        "hangs a frame on the wall",
        &[clicks.click(MAIN_HAND, [3, -60, 3], Direction::South, [0.5, 0.5, 1.0])],
        SETTLE,
    );
    session.step(
        "can't hang a second one there",
        &[clicks.click(MAIN_HAND, [3, -60, 3], Direction::South, [0.5, 0.5, 1.0])],
        SETTLE,
    );
    let hung = last_of(session, ITEM_FRAME);
    session.step(
        "hangs one on the floor",
        &[clicks.click(MAIN_HAND, [5, -61, 5], Direction::Up, [0.5, 1.0, 0.5])],
        SETTLE,
    );
    session.step("turns an empty frame", &[use_on(hung)], SETTLE);
    run(
        session,
        "item replace entity @s weapon.mainhand with minecraft:apple 3",
    );
    session.step("frames an apple", &[use_on(hung)], SETTLE);
    session.step("turns the apple", &[use_on(hung)], SETTLE);
    session.step("turns it again", &[use_on(hung)], SETTLE);
    show_saved(session, "@e[type=item_frame,limit=1,sort=nearest]");
    run(session, "tick freeze");
    session.step(
        "knocks the apple out",
        &[play::attack(hung), punch()],
        SETTLE,
    );
    session.step("breaks the frame", &[play::attack(hung), punch()], SETTLE);
    run(session, "kill @e[type=item]");
    run(session, "tick unfreeze");
    glow(session, &clicks);
    fixed(session);
    unsupported(session);
}

fn glow(session: &mut Session, clicks: &Sequence) {
    run(
        session,
        r#"item replace entity @s weapon.mainhand with minecraft:glow_item_frame[custom_name="Shiny"] 2"#,
    );
    session.step(
        "hangs a named glow frame",
        &[clicks.click(MAIN_HAND, [2, -59, 3], Direction::South, [0.5, 0.5, 1.0])],
        SETTLE,
    );
    let glowing = last_of(session, GLOW_ITEM_FRAME);
    run(session, "gamemode creative");
    run(
        session,
        "item replace entity @s weapon.mainhand with minecraft:stick",
    );
    session.step("frames a stick in creative", &[use_on(glowing)], SETTLE);
    show_saved(session, "@e[type=glow_item_frame,limit=1]");
    session.step(
        "breaks it in creative",
        &[play::attack(glowing), punch()],
        SETTLE,
    );
    run(session, "gamemode survival");
    session.step(
        "hangs another",
        &[clicks.click(MAIN_HAND, [2, -59, 3], Direction::South, [0.5, 0.5, 1.0])],
        SETTLE,
    );
    let glowing = last_of(session, GLOW_ITEM_FRAME);
    run(session, "tick freeze");
    session.step(
        "breaks the empty frame",
        &[play::attack(glowing), punch()],
        SETTLE,
    );
    run(session, "kill @e[type=item]");
    run(session, "tick unfreeze");
}

fn fixed(session: &mut Session) {
    run(
        session,
        r#"summon minecraft:item_frame 4 -60 4 {Facing:3b,Fixed:1b,Invisible:1b,ItemRotation:5b,Item:{id:"minecraft:apple",count:1}}"#,
    );
    let pinned = last_of(session, ITEM_FRAME);
    show_saved(session, "@e[type=item_frame,limit=1,sort=nearest]");
    session.step("can't turn a fixed frame", &[use_on(pinned)], SETTLE);
    session.step(
        "can't break a fixed frame",
        &[play::attack(pinned), punch()],
        SETTLE,
    );
    run(session, "kill @e[type=item_frame]");
}

fn unsupported(session: &mut Session) {
    run(session, "tick freeze");
    run(
        session,
        r#"summon minecraft:item_frame 6 -59 4 {Facing:3b,Item:{id:"minecraft:apple",count:1}}"#,
    );
    run(
        session,
        r#"summon minecraft:glow_item_frame 1 -60 4 {Facing:3b}"#,
    );
    run(session, "fill 6 -59 3 6 -59 3 minecraft:air");
    run(session, "fill 1 -60 3 1 -60 3 minecraft:air");
    step_ticks_at_once(session, CHECK_TICKS);
    run(session, "kill @e[type=item]");
    run(session, "tick unfreeze");
}
