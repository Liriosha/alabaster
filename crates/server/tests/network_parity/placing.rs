use std::net::SocketAddr;

use calcite_data::Direction;
use calcite_protocol::play;

use super::interaction::{MAIN_HAND, OFF_HAND, Sequence, select, turn};
use super::party::{Party, compare_parties};

pub const BUILDER: &str = "Builder";
pub const BYSTANDER: &str = "Bystander";

pub const PITCH: f32 = 30.0;
pub const SOUTH: f32 = 0.0;
pub const WEST: f32 = 90.0;
pub const NORTH: f32 = 180.0;
pub const EAST: f32 = -90.0;
pub const LOW: f32 = 0.25;
pub const HIGH: f32 = 0.75;
pub const MIDDLE: f32 = 0.5;

pub fn ground(x: i32, z: i32) -> [i32; 3] {
    [x, -61, z]
}

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), "place", build)
}

pub fn compare_more(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), "place more", build_more)
}

fn build(party: &mut Party<'_>) {
    let builder = Sequence::default();
    let stone = [2, -60, 0];
    let beside = [1, -60, 0];
    let bystander = Sequence::default();
    party.join(BUILDER);
    party.join(BYSTANDER);
    party.step(
        BYSTANDER,
        "places snow",
        &[bystander.place_on_top(ground(3, 2))],
    );
    party.step(
        BUILDER,
        "places stone",
        &[builder.place_on_top(ground(2, 0))],
    );
    party.step(
        BUILDER,
        "places stone beside it",
        &[builder.place_beside(stone, Direction::West, MIDDLE)],
    );
    party.step(
        BUILDER,
        "places stone on itself",
        &[builder.place_on_top(ground(0, 0))],
    );
    party.step(
        BUILDER,
        "replaces snow",
        &[builder.place_on_top([3, -60, 2])],
    );
    party.step(BUILDER, "stacks stone", &[builder.place_on_top(stone)]);
    party.step(
        BUILDER,
        "reaches too far",
        &[builder.place_on_top(ground(8, 0))],
    );
    party.step(
        BUILDER,
        "misses its block",
        &[builder.click(MAIN_HAND, ground(2, -1), Direction::Up, [3.0, 1.0, 0.5])],
    );
    party.step(
        BUILDER,
        "uses both hands",
        &[
            builder.place_on_top(ground(2, -1)),
            builder.click(OFF_HAND, ground(2, -1), Direction::Up, [0.5, 1.0, 0.5]),
        ],
    );
    party.step(BUILDER, "takes slabs", &[select(1)]);
    party.step(
        BUILDER,
        "places a slab",
        &[builder.place_on_top(ground(2, -2))],
    );
    party.step(
        BUILDER,
        "doubles it",
        &[builder.click(MAIN_HAND, [2, -60, -2], Direction::Up, [0.5, MIDDLE, 0.5])],
    );
    party.step(
        BUILDER,
        "hangs a top slab",
        &[builder.place_beside(beside, Direction::North, HIGH)],
    );
    party.step(
        BUILDER,
        "lays a bottom slab",
        &[builder.place_beside(stone, Direction::South, LOW)],
    );
    party.step(
        BUILDER,
        "doubles from the side",
        &[builder.place_beside([2, -60, 1], Direction::East, HIGH)],
    );
    party.step(BUILDER, "takes stairs", &[select(2)]);
    party.step(
        BUILDER,
        "places stairs south",
        &[builder.place_on_top(ground(-1, 2))],
    );
    let turns = [
        (WEST, ground(-2, 2)),
        (NORTH, ground(-1, 3)),
        (EAST, ground(-2, 1)),
    ];
    for (yaw, target) in turns {
        party.step(
            BUILDER,
            &format!("turns to {yaw}"),
            &turn([yaw, PITCH], true),
        );
        party.step(
            BUILDER,
            &format!("places stairs facing {yaw}"),
            &[builder.place_on_top(target)],
        );
    }
    party.step(
        BUILDER,
        "hangs upside-down stairs",
        &[builder.place_beside(beside, Direction::South, HIGH)],
    );
    party.step(BUILDER, "turns south", &turn([SOUTH, PITCH], true));
    party.step(BUILDER, "takes logs", &[select(3)]);
    party.step(
        BUILDER,
        "stands a log",
        &[builder.place_on_top(ground(-3, 0))],
    );
    party.step(
        BUILDER,
        "lays a log north",
        &[builder.place_beside([-3, -60, 0], Direction::North, MIDDLE)],
    );
    party.step(
        BUILDER,
        "lays a log east",
        &[builder.place_beside([-3, -60, 0], Direction::East, MIDDLE)],
    );
    party.leave(BUILDER);
}

fn build_more(party: &mut Party<'_>) {
    let builder = Sequence::default();
    let bystander = Sequence::default();
    party.join(BUILDER);
    party.join(BYSTANDER);
    party.step(BYSTANDER, "takes stone", &[select(1)]);
    party.step(
        BYSTANDER,
        "places stone",
        &[
            bystander.place_on_top(ground(2, 0)),
            bystander.place_on_top([2, -60, 0]),
            bystander.place_on_top(ground(2, -2)),
            bystander.place_on_top(ground(3, 2)),
        ],
    );
    party.step(BUILDER, "takes fences", &[select(4)]);
    party.step(
        BUILDER,
        "places a fence",
        &[builder.place_on_top(ground(3, 0))],
    );
    party.step(
        BUILDER,
        "extends the fence",
        &[builder.place_on_top(ground(4, 0))],
    );
    party.step(BUILDER, "takes walls", &[select(5)]);
    party.step(
        BUILDER,
        "places a wall",
        &[builder.place_on_top(ground(3, -2))],
    );
    party.step(
        BUILDER,
        "stacks a wall",
        &[builder.place_on_top([3, -60, -2])],
    );
    party.step(BUILDER, "takes panes", &[select(6)]);
    party.step(
        BUILDER,
        "places a pane",
        &[builder.place_on_top(ground(4, -2))],
    );
    party.step(
        BUILDER,
        "extends the pane",
        &[builder.place_on_top(ground(4, -1))],
    );
    party.step(BUILDER, "takes doors", &[select(7)]);
    party.step(
        BUILDER,
        "places a door",
        &[builder.place_on_top(ground(0, 3))],
    );
    party.step(
        BUILDER,
        "opens the door",
        &[builder.click(MAIN_HAND, [0, -60, 3], Direction::North, [0.5, 0.5, 0.0])],
    );
    party.step(
        BUILDER,
        "closes it from the top",
        &[builder.click(MAIN_HAND, [0, -59, 3], Direction::North, [0.5, 0.5, 0.0])],
    );
    party.step(
        BUILDER,
        "sneaks",
        &[play::player_input(true), play::client_tick_end()],
    );
    party.step(
        BUILDER,
        "places a door while sneaking",
        &[builder.place_beside([0, -60, 3], Direction::East, MIDDLE)],
    );
    party.step(
        BUILDER,
        "stands up",
        &[play::player_input(false), play::client_tick_end()],
    );
    party.step(BUILDER, "takes torches", &[select(8)]);
    party.step(
        BUILDER,
        "stands a torch",
        &[builder.place_on_top([2, -59, 0])],
    );
    party.step(
        BUILDER,
        "hangs a torch",
        &[builder.place_beside([3, -60, 2], Direction::West, MIDDLE)],
    );
    party.step(
        BUILDER,
        "has no torch left",
        &[builder.place_on_top(ground(1, -2))],
    );
    party.leave(BUILDER);
}
