use std::net::SocketAddr;

use super::commands::{run, step_ticks_at_once};
use super::interaction::Sequence;
use super::join::Session;
use super::placement::{CLEAR, KILL_DROPS, SETUP, hold};
use super::players::OPERATOR;
use super::scenario::compare_scenarios;
use super::waits::STEP;

const VAULT: [i32; 3] = [0, -60, 3];
const BUILD: &[&str] = &[
    "gamemode survival",
    "tick freeze",
    r#"setblock 0 -60 3 vault[facing=north]{config:{override_loot_table_to_display:"minecraft:blocks/dirt"}}"#,
];
const ACTIVATION_TICKS: u64 = 40;
const EJECTION_TICKS: u64 = 400;
const CHECKS: &[&str] = &[
    "data get block 0 -60 3 server_data.rewarded_players",
    "data get block 0 -60 3 server_data.items_to_eject",
    "data get block 0 -60 3 shared_data",
    "data get entity @s SelectedItem",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "vaults",
        &[(OPERATOR, unlock_vault)],
    )
}

fn unlock_vault(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    session.transcript.scattered_drops = true;
    let hand = Sequence::default();
    run(session, SETUP);
    run(session, BUILD);
    step_ticks_at_once(session, ACTIVATION_TICKS);
    hold(session, "stone");
    session.step("offers stone", &[hand.place_on_top(VAULT)], STEP);
    hold(session, "trial_key 2");
    session.step("inserts a trial key", &[hand.place_on_top(VAULT)], STEP);
    step_ticks_at_once(session, EJECTION_TICKS);
    run(session, CHECKS);
    session.step("tries again", &[hand.place_on_top(VAULT)], STEP);
    run(
        session,
        &[KILL_DROPS, CLEAR, "tick unfreeze", "gamemode creative"],
    );
}
