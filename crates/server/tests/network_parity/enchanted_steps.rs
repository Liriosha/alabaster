use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play::{self, MovePlayer};

use super::combat::sprint;
use super::farm::{alone, commands};
use super::party::{Party, compare_parties};
use super::players::OPERATOR;

const SETTLE: Duration = Duration::from_millis(600);
const STAND: Duration = Duration::from_millis(1500);
const GROUND: f64 = -60.0;
const SOUL_SAND_TOP: f64 = -60.125;
const RISE: f64 = 3.0;
const MELTING_TICKS: u32 = 130;
const SETUP: &[&str] = &[
    "gamerule random_tick_speed 0",
    "fill 3 -61 3 9 -61 9 minecraft:water",
    "fill -9 -61 3 -3 -61 3 minecraft:soul_sand",
    "setblock -6 -61 -6 minecraft:magma_block",
];
const FROST_BOOTS: &str = r#"item replace entity @s armor.feet with minecraft:diamond_boots[enchantments={"minecraft:frost_walker":1},unbreakable={}]"#;
const DEEP_FROST_BOOTS: &str = r#"item replace entity @s armor.feet with minecraft:diamond_boots[enchantments={"minecraft:frost_walker":2},unbreakable={}]"#;
const SOUL_BOOTS: &str = r#"item replace entity @s armor.feet with minecraft:diamond_boots[enchantments={"minecraft:soul_speed":3},unbreakable={}]"#;
const PLAIN_BOOTS: &str =
    "item replace entity @s armor.feet with minecraft:diamond_boots[unbreakable={}]";
const THAW: &str = "fill 3 -61 3 9 -61 9 minecraft:water replace minecraft:frosted_ice";
const DRAIN: &str = "fill 3 -61 3 9 -61 9 minecraft:grass_block";
const SCALD: &str = "damage @s 1 minecraft:hot_floor";

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), "enchanted-steps", walk)
}

fn moved([x, y, z]: [f64; 3], on_ground: bool) -> Vec<Vec<u8>> {
    let movement = MovePlayer {
        position: Some([x, y, z]),
        rotation: None,
        on_ground,
        horizontal_collision: false,
    };
    vec![play::move_player(&movement), play::client_tick_end()]
}

fn go(party: &mut Party<'_>, label: &str, path: &[([f64; 3], bool)]) {
    let mut packets: Vec<Vec<u8>> = path
        .iter()
        .flat_map(|&(position, on_ground)| moved(position, on_ground))
        .collect();
    packets.push(play::client_tick_end());
    party.step_for(OPERATOR, label, &packets, SETTLE);
}

fn frost(party: &mut Party<'_>) {
    commands(party, &[FROST_BOOTS], SETTLE);
    go(party, "walks onto the pool", &[([6.5, GROUND, 6.5], true)]);
    go(
        party,
        "walks across the pool",
        &[([7.5, GROUND, 6.5], true)],
    );
    commands(party, &[THAW], SETTLE);
    sprint(party, MELTING_TICKS);
    commands(party, &[DEEP_FROST_BOOTS], SETTLE);
    go(
        party,
        "jumps and lands on the pool",
        &[
            ([5.5, GROUND + RISE, 5.5], false),
            ([5.5, GROUND, 5.5], true),
        ],
    );
    commands(party, &[THAW], SETTLE);
    go(party, "leaves the pool", &[([0.5, GROUND, 0.5], true)]);
    sprint(party, MELTING_TICKS);
    commands(party, &[DRAIN], SETTLE);
}

fn scald(party: &mut Party<'_>) {
    commands(party, &["gamemode survival"], SETTLE);
    go(party, "stands on magma", &[([-5.5, GROUND, -5.5], true)]);
    party.step_for(
        OPERATOR,
        "waits on magma",
        &[play::client_tick_end()],
        STAND,
    );
    commands(party, &[SCALD], SETTLE);
    go(party, "leaves the magma", &[([0.5, GROUND, 0.5], true)]);
    commands(party, &[PLAIN_BOOTS, SCALD], SETTLE);
    commands(party, &["gamemode creative"], SETTLE);
}

fn soul(party: &mut Party<'_>) {
    go(
        party,
        "steps onto soul sand",
        &[([-5.5, SOUL_SAND_TOP, 3.5], true)],
    );
    commands(party, &[SOUL_BOOTS], SETTLE);
    go(
        party,
        "walks along the soul sand",
        &[([-6.5, SOUL_SAND_TOP, 3.5], true)],
    );
    go(party, "steps onto grass", &[([-6.5, GROUND, 4.5], true)]);
    go(
        party,
        "steps back onto soul sand",
        &[([-7.5, SOUL_SAND_TOP, 3.5], true)],
    );
    go(
        party,
        "jumps on soul sand",
        &[
            ([-7.5, SOUL_SAND_TOP + RISE, 3.5], false),
            ([-7.5, SOUL_SAND_TOP, 3.5], true),
        ],
    );
    commands(party, &["gamemode spectator"], SETTLE);
    commands(party, &["gamemode survival"], SETTLE);
    commands(party, &["gamemode creative"], SETTLE);
    commands(
        party,
        &["item replace entity @s armor.feet with minecraft:air"],
        SETTLE,
    );
    go(party, "leaves the soul sand", &[([0.5, GROUND, 0.5], true)]);
}

fn walk(party: &mut Party<'_>) {
    alone(party);
    commands(party, SETUP, SETTLE);
    frost(party);
    scald(party);
    soul(party);
}
