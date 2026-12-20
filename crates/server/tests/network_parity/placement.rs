use std::net::SocketAddr;

use calcite_data::Direction;
use calcite_protocol::play;

use super::commands::run;
use super::interaction::{Sequence, turn};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;
use super::waits::STEP;

pub(super) const SOUTH: f32 = 0.0;
pub(super) const EAST: f32 = -90.0;
pub(super) const LEVEL: f32 = 30.0;
pub(super) const DOWN: f32 = 80.0;
const MIDDLE: f32 = 0.5;
pub(super) const CLEAR: &str = "fill -4 -60 1 4 -56 6 air";
pub(super) const KILL_DROPS: &str = "kill @e[type=item]";
pub(super) const RESTORE: &str = "fill -4 -61 1 4 -61 6 grass_block";
pub(super) const SETUP: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamemode creative",
    "tp @s 0.5 -60 0.5 0 30",
    "clear",
];
const BASIN: &[&str] = &["fill -4 -61 1 4 -60 6 glass", "fill -3 -60 2 3 -60 5 water"];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "placement",
        &[(OPERATOR, place_families)],
    )
}

pub(super) fn ground(x: i32, z: i32) -> [i32; 3] {
    [x, -61, z]
}

pub(super) fn hold(session: &mut Session, item: &str) {
    run(
        session,
        &[&format!(
            "item replace entity @s weapon.mainhand with {item}"
        )],
    );
}

pub(super) fn place(session: &mut Session, hand: &Sequence, item: &str, spot: [i32; 3]) {
    hold(session, item);
    session.step(
        &format!("places {item} on {spot:?}"),
        &[hand.place_on_top(spot)],
        STEP,
    );
}

pub(super) fn place_beside(
    session: &mut Session,
    hand: &Sequence,
    item: &str,
    against: [i32; 3],
    face: Direction,
) {
    hold(session, item);
    session.step(
        &format!("places {item} against {against:?} {face:?}"),
        &[hand.place_beside(against, face, MIDDLE)],
        STEP,
    );
}

pub(super) fn look(session: &mut Session, yaw: f32, pitch: f32) {
    session.step(
        &format!("looks at {yaw} {pitch}"),
        &turn([yaw, pitch], true),
        STEP,
    );
}

pub(super) fn sneak(session: &mut Session, sneaking: bool) {
    session.step(
        &format!("sneaks {sneaking}"),
        &[play::player_input(sneaking), play::client_tick_end()],
        STEP,
    );
}

fn place_families(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    session.transcript.scattered_drops = true;
    let hand = Sequence::default();
    run(session, SETUP);
    place_in_water(session, &hand);
    run(session, &[CLEAR, KILL_DROPS, RESTORE]);
    place_containers(session, &hand);
    run(session, &[CLEAR, KILL_DROPS]);
    place_facing(session, &hand);
    run(session, &[CLEAR, KILL_DROPS]);
    place_powered(session, &hand);
    run(session, &[CLEAR, KILL_DROPS]);
    place_attached(session, &hand);
    run(session, &[CLEAR, KILL_DROPS]);
    place_plants(session, &hand);
}

fn place_containers(session: &mut Session, hand: &Sequence) {
    place(session, hand, "barrel", ground(-2, 2));
    look(session, SOUTH, DOWN);
    place(session, hand, "barrel", ground(-1, 2));
    place(session, hand, "dispenser", ground(0, 2));
    place(session, hand, "dropper", ground(1, 2));
    place(session, hand, "crafter", ground(2, 2));
    place(session, hand, "observer", ground(3, 2));
    place(session, hand, "piston", ground(-3, 2));
    look(session, SOUTH, LEVEL);
    place(session, hand, "sticky_piston", ground(-3, 1));
    place(session, hand, "chest", ground(-2, 3));
    place(session, hand, "chest", ground(-1, 3));
    place(session, hand, "trapped_chest", ground(0, 3));
    place(session, hand, "chest", ground(2, 3));
    sneak(session, true);
    place_beside(session, hand, "chest", [2, -60, 3], Direction::East);
    place_beside(session, hand, "chest", [-2, -60, 3], Direction::West);
    sneak(session, false);
    run(
        session,
        &["setblock 2 -60 4 waxed_exposed_copper_chest[facing=north]"],
    );
    place(session, hand, "copper_chest", ground(1, 4));
    place(session, hand, "oxidized_copper_chest", ground(-1, 4));
    place(session, hand, "weathered_copper_chest", ground(-2, 4));
    place(session, hand, "furnace", ground(-2, 1));
    place(session, hand, "smoker", ground(-1, 1));
    place(session, hand, "blast_furnace", ground(1, 1));
    place(session, hand, "ender_chest", ground(2, 1));
    place(session, hand, "hopper", ground(3, 1));
    place_beside(session, hand, "hopper", [3, -60, 1], Direction::East);
    place(session, hand, "lectern", ground(-3, 4));
    place(session, hand, "decorated_pot", ground(3, 4));
}

fn place_facing(session: &mut Session, hand: &Sequence) {
    for (index, item) in [
        "loom",
        "stonecutter",
        "white_glazed_terracotta",
        "carved_pumpkin",
        "jack_o_lantern",
        "beehive",
        "bee_nest",
    ]
    .iter()
    .enumerate()
    {
        place(session, hand, item, ground(index as i32 - 3, 2));
    }
    for (index, item) in [
        "chiseled_bookshelf",
        "end_portal_frame",
        "anvil",
        "oak_shelf",
        "dried_ghast",
    ]
    .iter()
    .enumerate()
    {
        place(session, hand, item, ground(index as i32 - 3, 3));
    }
    look(session, EAST, LEVEL);
    place(session, hand, "chipped_anvil", ground(-3, 4));
    place(session, hand, "rail", ground(-2, 4));
    place(session, hand, "powered_rail", ground(-1, 4));
    place(session, hand, "blast_furnace", ground(0, 4));
    look(session, SOUTH, LEVEL);
    place(session, hand, "end_rod", ground(2, 4));
    place(session, hand, "end_rod", [2, -60, 4]);
    place_beside(
        session,
        hand,
        "lightning_rod",
        [3, -60, 3],
        Direction::South,
    );
    place_beside(
        session,
        hand,
        "amethyst_cluster",
        [-3, -60, 3],
        Direction::Up,
    );
    place_beside(
        session,
        hand,
        "small_amethyst_bud",
        [-3, -60, 2],
        Direction::North,
    );
    place(session, hand, "brown_mushroom_block", ground(-3, 5));
    place(session, hand, "brown_mushroom_block", ground(-2, 5));
    place(session, hand, "mushroom_stem", ground(-1, 5));
    place_beside(
        session,
        hand,
        "infested_deepslate",
        [1, -60, 5],
        Direction::East,
    );
    place(session, hand, "jukebox", ground(3, 5));
}

fn place_powered(session: &mut Session, hand: &Sequence) {
    run(
        session,
        &[
            "setblock -2 -60 3 redstone_block",
            "setblock 2 -60 3 redstone_block",
            "setblock 0 -61 3 hay_block",
            "setblock 1 -61 2 oak_planks",
        ],
    );
    place(session, hand, "redstone_lamp", ground(-2, 2));
    place(session, hand, "redstone_lamp", ground(-3, 2));
    place(session, hand, "oak_shelf", ground(-2, 4));
    place(session, hand, "crafter", ground(2, 2));
    place(session, hand, "campfire", ground(0, 3));
    place(session, hand, "soul_campfire", ground(-1, 3));
    place(session, hand, "note_block", ground(1, 2));
    place(session, hand, "note_block", ground(0, 2));
    place_beside(session, hand, "hopper", [2, -60, 3], Direction::Up);
}

fn place_in_water(session: &mut Session, hand: &Sequence) {
    run(session, BASIN);
    let row = [
        "iron_chain",
        "copper_grate",
        "heavy_core",
        "barrier",
        "waxed_copper_grate",
        "copper_chain",
        "mangrove_roots",
    ];
    for (index, item) in row.iter().enumerate() {
        place(session, hand, item, ground(index as i32 - 3, 2));
    }
    let row = [
        "dead_horn_coral",
        "dead_brain_coral",
        "dried_ghast",
        "ender_chest",
        "copper_golem_statue",
        "campfire",
        "chest",
    ];
    for (index, item) in row.iter().enumerate() {
        place(session, hand, item, ground(index as i32 - 3, 3));
    }
    let row = [
        "rail",
        "lightning_rod",
        "amethyst_cluster",
        "decorated_pot",
        "oak_shelf",
        "exposed_lightning_rod",
        "brain_coral",
    ];
    for (index, item) in row.iter().enumerate() {
        place(session, hand, item, ground(index as i32 - 3, 4));
    }
    place_beside(
        session,
        hand,
        "brain_coral_fan",
        [4, -60, 5],
        Direction::West,
    );
    place_beside(
        session,
        hand,
        "dead_tube_coral_fan",
        [-4, -60, 5],
        Direction::East,
    );
    place(session, hand, "lantern", ground(0, 5));
    place(session, hand, "ladder", ground(1, 5));
    place_beside(session, hand, "ladder", [-1, -60, 6], Direction::North);
}

const WALL: &[&str] = &[
    "fill -3 -60 4 3 -58 4 stone",
    "setblock -3 -60 2 jungle_log",
    "setblock 3 -58 2 stone",
    "setblock 0 -60 2 oak_fence",
    "setblock -1 -58 1 stone",
];

fn place_attached(session: &mut Session, hand: &Sequence) {
    run(session, WALL);
    place_beside(session, hand, "ladder", [-2, -60, 4], Direction::North);
    place_beside(session, hand, "ladder", [-2, -60, 3], Direction::North);
    place_beside(
        session,
        hand,
        "white_banner",
        [-1, -60, 4],
        Direction::North,
    );
    place(session, hand, "white_banner", ground(-1, 1));
    place_beside(session, hand, "zombie_head", [1, -60, 4], Direction::North);
    place(session, hand, "skeleton_skull", ground(2, 1));
    place_beside(
        session,
        hand,
        "redstone_torch",
        [2, -60, 4],
        Direction::North,
    );
    place_beside(session, hand, "torch", [3, -59, 4], Direction::North);
    place_beside(session, hand, "cocoa_beans", [-3, -60, 2], Direction::North);
    place_beside(session, hand, "lantern", [3, -58, 2], Direction::Down);
    place(session, hand, "soul_lantern", ground(-2, 1));
    place_beside(session, hand, "bell", [0, -59, 4], Direction::North);
    place(session, hand, "bell", ground(1, 2));
    place_beside(session, hand, "bell", [-1, -58, 1], Direction::Down);
    place_beside(session, hand, "bell", [0, -60, 2], Direction::West);
    place_beside(
        session,
        hand,
        "shelf_mushroom",
        [-3, -60, 2],
        Direction::South,
    );
    place_beside(
        session,
        hand,
        "creeper_head",
        [-3, -59, 4],
        Direction::North,
    );
    look(session, SOUTH, DOWN);
    place_beside(session, hand, "piglin_head", [-3, -58, 4], Direction::Up);
    look(session, SOUTH, LEVEL);
}

const GARDEN: &[&str] = &[
    "fill -3 -60 5 3 -58 5 stone",
    "setblock 3 -59 1 stone",
    "setblock -3 -59 4 stone",
    "setblock 1 -60 1 oak_log",
    "setblock 3 -61 3 water",
    "setblock -2 -61 3 water",
    "setblock 0 -61 4 clay",
];

fn place_plants(session: &mut Session, hand: &Sequence) {
    run(session, GARDEN);
    place(session, hand, "sunflower", ground(-3, 2));
    place(session, hand, "tall_grass", ground(-3, 3));
    place(session, hand, "peony", ground(3, 1));
    place(session, hand, "small_dripleaf", ground(0, 4));
    place(session, hand, "big_dripleaf", ground(1, 4));
    place(session, hand, "big_dripleaf", [1, -60, 4]);
    place(session, hand, "pink_petals", ground(-2, 2));
    place(session, hand, "pink_petals", ground(-2, 2));
    place(session, hand, "leaf_litter", ground(-1, 2));
    place(session, hand, "sea_pickle", ground(0, 2));
    place(session, hand, "sea_pickle", ground(0, 2));
    place(session, hand, "turtle_egg", ground(1, 2));
    place(session, hand, "turtle_egg", ground(1, 2));
    place(session, hand, "mangrove_propagule", ground(2, 2));
    place(session, hand, "bamboo", ground(2, 3));
    place(session, hand, "bamboo", [2, -60, 3]);
    place(session, hand, "bamboo", [2, -59, 3]);
    place_beside(session, hand, "vine", [-1, -59, 5], Direction::North);
    place_beside(session, hand, "vine", [-1, -59, 4], Direction::North);
    place_beside(session, hand, "glow_lichen", [2, -59, 5], Direction::North);
    place_beside(session, hand, "glow_lichen", [2, -59, 4], Direction::Up);
    place(session, hand, "white_concrete_powder", [-2, -62, 3]);
    place(session, hand, "red_concrete_powder", ground(-1, 1));
    place(session, hand, "farmland", ground(-3, 4));
    place(session, hand, "farmland", ground(-2, 4));
    place(session, hand, "oak_leaves", ground(2, 1));
    place(session, hand, "birch_leaves", ground(-3, 1));
    place(session, hand, "seagrass", [3, -62, 3]);
    place(session, hand, "pitcher_pod", ground(0, 3));
}
