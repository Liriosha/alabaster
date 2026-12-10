use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play;

use super::combat::sprinted;
use super::commands::run;
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;
use super::sight::short_view;
use super::waits::STEP;

pub const GROUP: &str = "infiniburn";

const BURN_OUT_TICKS: u32 = 3000;
const LAST_FIRE_TICK: u32 = 60;
const LIT: &[&str] = &[
    "gamerule fire_spread_radius_around_player -1",
    "execute in burn:pit run forceload add 0 0",
    "execute in burn:pit run setblock 2 1 2 minecraft:fire",
    "execute in burn:pit run setblock 8 1 8 minecraft:netherrack",
    "execute in burn:pit run setblock 8 2 8 minecraft:fire",
    "execute in burn:pit if block 2 1 2 minecraft:fire",
    "execute in burn:pit if block 8 2 8 minecraft:fire",
];
const LEFT: &[&str] = &[
    "execute in burn:pit if block 2 1 2 minecraft:fire",
    "execute in burn:pit if block 8 2 8 minecraft:fire",
    "execute in burn:pit run setblock 2 1 2 minecraft:air",
    "execute in burn:pit run setblock 8 2 8 minecraft:air",
];

const TRAVEL: Duration = Duration::from_secs(6);
const FLY: &[&str] = &["gamemode spectator"];
const SHORT: &str = "execute in burn:pit run tp @s 0.5 8 0.5";
const TALL: &str = "execute in burn:tower run tp @s 0.5 300 0.5";

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios((vanilla, None), (ours, None), GROUP, &[(OPERATOR, burn)])
}

fn burn(session: &mut Session) {
    run(session, LIT);
    sprinted(session, BURN_OUT_TICKS);
    run(session, LEFT);
    sprinted(session, LAST_FIRE_TICK);
    session.transcript.confirm_teleports = true;
    session.step("shortens view", &[short_view()], STEP);
    run(session, FLY);
    session.step(
        "enters the dimension 16 blocks tall",
        &[play::chat_command(SHORT)],
        TRAVEL,
    );
    session.step(
        "enters the dimension 512 blocks tall",
        &[play::chat_command(TALL)],
        TRAVEL,
    );
}
