use std::net::SocketAddr;
use std::time::Duration;

use calcite_data::Direction;

use super::commands;
use super::interaction::{MAIN_HAND, Sequence};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

pub const GROUP: &str = "block-use-triggers";
const SETTLE: Duration = Duration::from_millis(1500);
const SIDE: [f32; 3] = [0.5, 0.5, 0.0];

const SCENE: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule block_drops false",
    "tp @s 0.5 -60 0.5 0 60",
    "gamemode survival",
    "tick freeze",
    "item replace entity @s weapon.mainhand with minecraft:stone 2",
];
const ADVANCEMENTS: [&str; 13] = [
    "stone_counted",
    "stone_below",
    "clicked_grass",
    "any_left",
    "lever_on",
    "lever_tool",
    "any_lever",
    "log_axis",
    "chest_entity",
    "named_chest",
    "other_chest",
    "empty_chest",
    "smoked",
];
const LEVER: &[&str] = &["clear @s", "setblock 1 -60 2 minecraft:lever[face=floor]"];
const LOG: &[&str] = &[
    "setblock -1 -60 2 minecraft:oak_log[axis=y]",
    "item replace entity @s weapon.mainhand with minecraft:iron_axe",
];
const CHEST: &[&str] =
    &["item replace entity @s weapon.mainhand with minecraft:chest[custom_name=\"Box\"]"];
const SMOKE: &[&str] = &[
    "setblock 0 -61 3 minecraft:campfire[lit=true]",
    "setblock 0 -59 3 minecraft:stone",
    "item replace entity @s weapon.mainhand with minecraft:dirt",
];
const POLISH: &[&str] = &[
    "fill -1 -60 0 2 -59 3 minecraft:air",
    "setblock 2 -60 2 minecraft:oak_planks",
    "setblock 1 -60 2 minecraft:stone",
    "setblock 1 -59 2 minecraft:water",
    "setblock -1 -60 2 minecraft:stone",
    "item replace entity @s weapon.mainhand with minecraft:stick[minecraft:block_transformer=\"uses:polish\"] 5",
];
const CLEARED: &[&str] = &[
    "clear @s",
    "fill -1 -60 0 2 -59 3 minecraft:air",
    "setblock 0 -61 3 minecraft:grass_block",
    "tick unfreeze",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios((vanilla, None), (ours, None), GROUP, &[(OPERATOR, uses)])
}

fn used(session: &mut Session, label: &str, packet: Vec<u8>) {
    session.step(label, &[packet], SETTLE);
    commands::check_granted(session, "uses", &ADVANCEMENTS);
}

fn uses(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    commands::run(session, SCENE);
    let hand = Sequence::default();
    used(
        session,
        "places the first of two stones on grass",
        hand.place_on_top([1, -61, 1]),
    );
    used(
        session,
        "places the last stone on grass",
        hand.place_on_top([0, -61, 1]),
    );
    commands::run(session, LEVER);
    used(
        session,
        "flips a lever with an empty hand",
        hand.click(MAIN_HAND, [1, -60, 2], Direction::Up, [0.5, 0.1, 0.5]),
    );
    commands::run(session, LOG);
    used(
        session,
        "strips an upright log",
        hand.click(MAIN_HAND, [-1, -60, 2], Direction::North, SIDE),
    );
    commands::run(session, CHEST);
    used(session, "places a chest", hand.place_on_top([-1, -61, 0]));
    commands::run(session, SMOKE);
    used(
        session,
        "places dirt on stone above a lit campfire",
        hand.place_on_top([0, -59, 3]),
    );
    commands::run(session, POLISH);
    used(
        session,
        "turns planks into a log with a pack's transformer",
        hand.click(MAIN_HAND, [2, -60, 2], Direction::North, SIDE),
    );
    used(
        session,
        "turns stone under water into glass by the fallback",
        hand.click(MAIN_HAND, [1, -60, 2], Direction::North, SIDE),
    );
    used(
        session,
        "clicks the top of a stone no transform takes",
        hand.click(MAIN_HAND, [-1, -60, 2], Direction::Up, [0.5, 1.0, 0.5]),
    );
    used(
        session,
        "turns the stone into gold by the second transform",
        hand.click(MAIN_HAND, [-1, -60, 2], Direction::North, SIDE),
    );
    commands::run(session, CLEARED);
    commands::resave_chunks(session, &["0 -60 0"]);
}
