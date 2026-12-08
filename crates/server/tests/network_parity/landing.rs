use std::net::SocketAddr;

use calcite_protocol::play::{self, MovePlayer};

use super::combat::{HURT_COOLDOWN_TICKS, command, creep, sprint};
use super::party::{Party, compare_parties};
use super::players::OPERATOR;
use super::sight::short_view;

pub const FALLER: &str = "Faller";
const OPERATOR_STOPS: [[f64; 2]; 2] = [[-8.5, 0.5], [-17.5, 0.5]];
const FALLER_STOPS: [[f64; 2]; 1] = [[7.5, 0.5]];
const GRASS: [f64; 3] = [7.5, -60.0, 0.5];
const HAY: [f64; 3] = [7.5, -60.0, 2.5];
const BED: [f64; 3] = [8.5, -59.4375, 2.5];
const STEP: f64 = 2.5;
const HIGH: f64 = 9.0;
const SUPPORT_RESEND_TICKS: u32 = 200;

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), "combat-fall", fall)
}

fn moving([x, y, z]: [f64; 3], on_ground: bool) -> [Vec<u8>; 2] {
    let movement = MovePlayer {
        position: Some([x, y, z]),
        rotation: None,
        on_ground,
        horizontal_collision: false,
    };
    [play::move_player(&movement), play::client_tick_end()]
}

fn fall_onto(party: &mut Party<'_>, label: &str, [x, y, z]: [f64; 3], heights: &[f64]) {
    let mut packets = Vec::new();
    let mut height = 0.0;
    for rise in heights {
        height += rise;
        packets.extend(moving([x, y + height, z], false));
    }
    for drop in heights {
        height -= drop;
        packets.extend(moving([x, y + height, z], height == 0.0));
    }
    party.step(FALLER, &format!("falls {label}"), &packets);
    sprint(party, HURT_COOLDOWN_TICKS);
}

fn fall(party: &mut Party<'_>) {
    party.join(OPERATOR);
    party.step(OPERATOR, "shortens view", &[short_view()]);
    command(
        party,
        OPERATOR,
        &["gamerule natural_health_regeneration false"],
    );
    command(party, OPERATOR, &["setblock 7 -61 2 minecraft:hay_block"]);
    command(
        party,
        OPERATOR,
        &["setblock 8 -60 2 minecraft:red_bed[facing=east,part=foot]"],
    );
    creep(party, OPERATOR, &OPERATOR_STOPS);
    party.join(FALLER);
    party.step(FALLER, "shortens view", &[short_view()]);
    creep(party, FALLER, &FALLER_STOPS);
    sprint(party, SUPPORT_RESEND_TICKS);
    fall_onto(party, "from a step", GRASS, &[STEP]);
    fall_onto(party, "onto grass", GRASS, &[HIGH]);
    fall_onto(party, "onto hay", HAY, &[HIGH]);
    fall_onto(party, "onto a bed", BED, &[HIGH]);
    command(party, OPERATOR, &["gamemode creative Faller"]);
    fall_onto(party, "in creative", GRASS, &[HIGH]);
    command(party, OPERATOR, &["gamemode survival Faller"]);
    command(party, OPERATOR, &["damage Faller 10"]);
    sprint(party, HURT_COOLDOWN_TICKS);
    fall_onto(party, "to its death", GRASS, &[HIGH]);
    party.leave(FALLER);
}
