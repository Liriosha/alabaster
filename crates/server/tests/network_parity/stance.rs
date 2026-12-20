use std::net::SocketAddr;

use calcite_data::packets::play::serverbound;
use calcite_protocol::configuration;
use calcite_protocol::play::{self, PlayerAction};

use super::join::{Session, information};
use super::scenario::{Script, compare_scenarios};
use super::waits::STEP;

pub const SNEAKER: &str = "Sneaker";
pub const SPRINTER: &str = "Sprinter";
pub const HATLESS: &str = "Hatless";
pub const HOLDER: &str = "Holder";
const ANY_ENTITY: i32 = 0;
const WITHOUT_HAT: u8 = 0x3f;
const LEFT_HAND: i32 = 0;
const SWORD_SLOT: i16 = 0;
const EMPTY_SLOT: i16 = 2;
const OUTSIDE_HOTBAR: i16 = 9;

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    let scenarios: [(&str, Script); 4] = [
        (SNEAKER, sneak),
        (SPRINTER, sprint),
        (HATLESS, hide_hat),
        (HOLDER, hold),
    ];
    compare_scenarios((vanilla, None), (ours, None), "stance", &scenarios)
}

fn command(action: PlayerAction) -> Vec<u8> {
    play::player_command(ANY_ENTITY, action)
}

fn sneak(session: &mut Session) {
    session.step(
        "shift down",
        &[play::player_input(true), play::client_tick_end()],
        STEP,
    );
    session.step(
        "try to glide",
        &[command(PlayerAction::StartFallFlying)],
        STEP,
    );
    session.step(
        "shift up",
        &[play::player_input(false), play::client_tick_end()],
        STEP,
    );
}

fn sprint(session: &mut Session) {
    session.step(
        "start sprinting",
        &[command(PlayerAction::StartSprinting)],
        STEP,
    );
    session.step(
        "start again",
        &[command(PlayerAction::StartSprinting)],
        STEP,
    );
    session.step(
        "stop sprinting",
        &[command(PlayerAction::StopSprinting)],
        STEP,
    );
    session.step("fly unasked", &[play::player_abilities_request(true)], STEP);
}

fn hide_hat(session: &mut Session) {
    let mut changed = information();
    changed.model_customisation = WITHOUT_HAT;
    changed.main_hand = LEFT_HAND;
    let mut packet = configuration::client_information(&changed).expect("short");
    packet[0] = serverbound::CLIENT_INFORMATION as u8;
    session.step("hide hat", &[packet], STEP);
}

fn hold(session: &mut Session) {
    session.step("hold sword", &[play::set_carried_item(SWORD_SLOT)], STEP);
    session.step(
        "outside hotbar",
        &[play::set_carried_item(OUTSIDE_HOTBAR)],
        STEP,
    );
    session.step("empty hand", &[play::set_carried_item(EMPTY_SLOT)], STEP);
}
