use std::net::SocketAddr;
use std::time::Duration;

use calcite_data::Direction;
use calcite_protocol::play::{self, PlayerAction};

use super::combat::MEDIC;
use super::farm::commands;
use super::interaction::{MAIN_HAND, Sequence};
use super::party::{Party, compare_parties};
use super::players::OPERATOR;

pub const GROUP: &str = "two-sleepers";
const SETTLE: Duration = Duration::from_millis(1000);
const NIGHT_PASSING: Duration = Duration::from_secs(7);
const ANY_ENTITY: i32 = 0;
const TOP: [f32; 3] = [0.5, 0.5625, 0.5];
const OPERATOR_BED: [i32; 3] = [40, -60, 0];
const MEDIC_BED: [i32; 3] = [40, -60, 163];
const SETUP: &[&str] = &[
    "tick freeze",
    "weather clear",
    "gamemode survival @a",
    "setblock 40 -60 0 red_bed[facing=east,part=foot]",
    "setblock 41 -60 0 red_bed[facing=east,part=head]",
    "setblock 40 -60 163 white_bed[facing=east,part=foot]",
    "setblock 41 -60 163 white_bed[facing=east,part=head]",
];
const NIGHT: &[&str] = &[
    "tp @s 40.9 -59.4375 0.5 -90 0",
    "tp Medic 40.9 -59.4375 163.5 -90 0",
    "time set 18000",
];
const DAY_CHECKS: &[&str] = &[
    "time query daytime",
    "data get entity @s SleepTimer",
    "data get entity Medic SleepTimer",
];
const HALF_ENOUGH: &str = "gamerule players_sleeping_percentage 50";
const ALL_NEEDED: &str = "gamerule players_sleeping_percentage 100";
const ON_THE_GROUND: &[&str] = &[
    "gamemode survival Medic",
    "tp @s 38.5 -60 0.5 -90 0",
    "tp Medic 38.5 -60 163.5 -90 0",
];
const DONE: &[&str] = &[
    "gamerule block_drops false",
    "fill 40 -60 0 41 -60 0 air",
    "fill 40 -60 163 41 -60 163 air",
    "gamerule block_drops true",
    "time set 1000",
    "tick unfreeze",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), GROUP, sleep_together)
}

fn lie_down(party: &mut Party<'_>, (who, hand): (&str, &Sequence), bed: [i32; 3], label: &str) {
    party.step_for(
        who,
        label,
        &[hand.click(MAIN_HAND, bed, Direction::Up, TOP)],
        NIGHT_PASSING,
    );
}

fn sleep_together(party: &mut Party<'_>) {
    party.join(OPERATOR);
    party.confirm_teleports(OPERATOR);
    party.join(MEDIC);
    party.confirm_teleports(MEDIC);
    let operator = Sequence::default();
    let medic = Sequence::default();
    commands(party, SETUP, SETTLE);
    commands(party, NIGHT, SETTLE);
    lie_down(
        party,
        (OPERATOR, &operator),
        OPERATOR_BED,
        "lies down while the other stays up",
    );
    lie_down(
        party,
        (MEDIC, &medic),
        MEDIC_BED,
        "lies down too, so the night passes",
    );
    commands(party, DAY_CHECKS, SETTLE);
    commands(party, NIGHT, SETTLE);
    lie_down(
        party,
        (OPERATOR, &operator),
        OPERATOR_BED,
        "lies down again",
    );
    party.step_for(
        MEDIC,
        "joins the sleeper",
        &[medic.click(MAIN_HAND, MEDIC_BED, Direction::Up, TOP)],
        SETTLE,
    );
    party.step_for(
        MEDIC,
        "gets up before morning",
        &[play::player_command(ANY_ENTITY, PlayerAction::StopSleeping)],
        NIGHT_PASSING,
    );
    commands(party, DAY_CHECKS, SETTLE);
    commands(party, &[HALF_ENOUGH], SETTLE);
    commands(party, NIGHT, SETTLE);
    lie_down(
        party,
        (OPERATOR, &operator),
        OPERATOR_BED,
        "lies down alone when half the players are enough",
    );
    commands(party, DAY_CHECKS, SETTLE);
    commands(party, &[ALL_NEEDED, "gamemode spectator Medic"], SETTLE);
    commands(party, NIGHT, SETTLE);
    lie_down(
        party,
        (OPERATOR, &operator),
        OPERATOR_BED,
        "lies down beside a spectator",
    );
    commands(party, DAY_CHECKS, SETTLE);
    commands(party, ON_THE_GROUND, SETTLE);
    commands(party, DONE, SETTLE);
    party.leave(MEDIC);
    party.leave(OPERATOR);
}
