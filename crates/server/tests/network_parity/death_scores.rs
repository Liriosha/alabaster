use std::net::SocketAddr;

use super::combat::{
    HURT_COOLDOWN_TICKS, OPERATOR_STOPS, VICTIM, WATCHER_STOPS, command, creep, sprint,
};
use super::party::{Party, compare_parties};
use super::players::OPERATOR;
use super::sight::short_view;

pub const GROUP: &str = "death-scores";
const BODY_TICKS: u32 = 120;
const SETUP: &[&str] = &[
    "gamerule keep_inventory true",
    "team add reds",
    "team modify reds color red",
    "team join reds Operator",
    "team add blues",
    "team modify blues color blue",
    "team join blues Victim",
    "scoreboard objectives add deaths deathCount",
    "scoreboard objectives setdisplay sidebar deaths",
    "scoreboard objectives add slain playerKillCount",
    "scoreboard objectives setdisplay list slain",
    "scoreboard objectives add fallen minecraft.custom:minecraft.deaths",
    "scoreboard objectives setdisplay below_name fallen",
    "scoreboard objectives add byred killedByTeam.red",
    "scoreboard objectives setdisplay sidebar.team.red byred",
    "scoreboard objectives add onblue teamkill.blue",
    "scoreboard objectives setdisplay sidebar.team.blue onblue",
    "scoreboard objectives add total totalKillCount",
    "scoreboard objectives setdisplay sidebar.team.green total",
];
const NEAR: &str = "tp @s 5.5 -60 0.5 -90 0";
const LANDING: [[f64; 2]; 1] = [[5.5, 0.5]];
const KILL: &str = "damage Victim 100 minecraft:player_attack by Operator";

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), GROUP, scored)
}

fn scored(party: &mut Party<'_>) {
    party.join(OPERATOR);
    party.step(OPERATOR, "shortens view", &[short_view()]);
    creep(party, OPERATOR, &OPERATOR_STOPS);
    party.confirm_teleports(OPERATOR);
    command(party, OPERATOR, &[NEAR]);
    creep(party, OPERATOR, &LANDING);
    party.join(VICTIM);
    party.step(VICTIM, "shortens view", &[short_view()]);
    creep(party, VICTIM, &WATCHER_STOPS);
    for line in SETUP {
        command(party, OPERATOR, &[line]);
    }
    sprint(party, HURT_COOLDOWN_TICKS);
    command(party, OPERATOR, &[KILL]);
    sprint(party, BODY_TICKS);
    party.leave(VICTIM);
}
