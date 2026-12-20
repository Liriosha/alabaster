use std::net::SocketAddr;
use std::time::Duration;

use calcite_data::packets::play::serverbound;
use calcite_protocol::configuration;
use calcite_protocol::play::{self, MovePlayer};

use super::join::information;
use super::party::{Party, compare_parties};

pub const WATCHER: &str = "Watcher";
pub const STRIDER: &str = "Strider";
const SHORT_VIEW: i8 = 2;
const GROUND: f64 = -60.0;
const START_X: f64 = 3.5;
const LANE_Z: f64 = 0.5;
const HOP: f64 = 0.0625;
const CREEP: f64 = 1.0;
const STRIDE: f64 = 9.0;
const STRIDES: u32 = 5;
const TURN: [f32; 2] = [45.0, 20.0];
const SWORD_SLOT: i16 = 0;
const GENERATION: Duration = Duration::from_secs(10);

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), "sight", meet)
}

fn meet(party: &mut Party<'_>) {
    party.join(WATCHER);
    party.step(WATCHER, "shortens view", &[short_view()]);
    party.join(STRIDER);
    party.step(STRIDER, "shortens view", &[short_view()]);
    party.step(STRIDER, "turns", &moving(None, Some(TURN), true));
    party.step(
        STRIDER,
        "stops flying",
        &[play::player_abilities_request(false)],
    );
    party.step(
        STRIDER,
        "hops",
        &moving(Some([START_X, GROUND + HOP, LANE_Z]), None, false),
    );
    party.step(
        STRIDER,
        "lands",
        &moving(Some([START_X, GROUND, LANE_Z]), None, true),
    );
    party.step(
        STRIDER,
        "sneaks",
        &[play::player_input(true), play::client_tick_end()],
    );
    let crept = START_X + CREEP;
    party.step(
        STRIDER,
        "creeps",
        &moving(Some([crept, GROUND, LANE_Z]), None, true),
    );
    party.step(STRIDER, "punches", &[punch()]);
    party.step(
        STRIDER,
        "draws a sword",
        &[play::set_carried_item(SWORD_SLOT)],
    );
    party.step(
        STRIDER,
        "stands up",
        &[play::player_input(false), play::client_tick_end()],
    );
    party.step(
        STRIDER,
        "takes off",
        &[play::player_abilities_request(true)],
    );
    for stride in (1..=STRIDES).chain((0..STRIDES).rev()) {
        let x = crept + STRIDE * f64::from(stride);
        party.step(
            STRIDER,
            &format!("flies to {x}"),
            &moving(Some([x, GROUND, LANE_Z]), None, true),
        );
        if stride == STRIDES {
            party.step_for(
                STRIDER,
                "hovers while the world generates",
                &[play::client_tick_end()],
                GENERATION,
            );
        }
    }
    party.step(WATCHER, "punches", &[punch()]);
    party.leave(STRIDER);
}

pub fn short_view() -> Vec<u8> {
    let mut changed = information();
    changed.view_distance = SHORT_VIEW;
    let mut packet = configuration::client_information(&changed).expect("short");
    packet[0] = serverbound::CLIENT_INFORMATION as u8;
    packet
}

pub(super) fn moving(
    position: Option<[f64; 3]>,
    rotation: Option<[f32; 2]>,
    on_ground: bool,
) -> [Vec<u8>; 2] {
    let movement = MovePlayer {
        position,
        rotation,
        on_ground,
        horizontal_collision: false,
    };
    [play::move_player(&movement), play::client_tick_end()]
}

pub fn punch() -> Vec<u8> {
    vec![serverbound::PUNCH as u8]
}
