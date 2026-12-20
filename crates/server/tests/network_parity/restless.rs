use std::net::SocketAddr;
use std::time::Duration;

use calcite_data::Direction;
use calcite_protocol::play::{self, PlayerAction};

use super::farm::commands;
use super::interaction::{MAIN_HAND, Sequence};
use super::party::{Party, compare_parties};
use super::players::OPERATOR;

pub const GROUP: &str = "restless";
const SETTLE: Duration = Duration::from_millis(1000);
const ANY_ENTITY: i32 = 0;
const TOP: [f32; 3] = [0.5, 0.5625, 0.5];
const BED: [i32; 3] = [40, -60, 0];
const SETUP: &[&str] = &[
    "tick freeze",
    "weather clear",
    "gamemode survival",
    "gamerule mob_drops false",
    "time set 18000",
    "setblock 40 -60 0 red_bed[facing=east,part=foot]",
    "setblock 41 -60 0 red_bed[facing=east,part=head]",
];
const BESIDE: &str = "tp @s 40.9 -59.4375 0.5 -90 0";
const STILL: &str = "NoAI:1b,NoGravity:1b,Silent:1b,PersistenceRequired:1b";
const NEIGHBOURS: [(&str, &str, &str); 9] = [
    ("zombie", "47.5 -60 0.5", "a zombie inside the monster box"),
    ("slime", "47.5 -60 0.5", "a slime, which isn't a monster"),
    ("hoglin", "47.5 -60 0.5", "a hoglin, which isn't a monster"),
    ("piglin", "47.5 -60 0.5", "a calm piglin"),
    (
        "creeper",
        "41.5 -60 8.75",
        "a creeper whose box crosses the near edge",
    ),
    (
        "zombie",
        "49.75 -60 0.5",
        "a zombie whose box crosses the far side",
    ),
    ("zombie", "49.85 -60 0.5", "a zombie just past the far side"),
    (
        "zombie",
        "41.5 -54.9 3.5",
        "a zombie floating just over the top",
    ),
    ("zombie", "41.5 -55.1 3.5", "a zombie floating into the top"),
];
const KILL: &str = "kill @e[type=!player]";
const DEATH_TICKS: &str = "tick step 25";
const DYING: Duration = Duration::from_secs(3);
const DONE: &[&str] = &[
    "kill @e[type=!player]",
    "gamemode survival",
    "tp @s 38.5 -60 0.5 -90 0",
    "gamerule block_drops false",
    "fill 40 -60 0 41 -60 0 air",
    "gamerule block_drops true",
    "time set 1000",
    "tick unfreeze",
    "gamerule mob_drops true",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), GROUP, try_to_rest)
}

fn try_to_rest(party: &mut Party<'_>) {
    party.join(OPERATOR);
    party.confirm_teleports(OPERATOR);
    let hand = Sequence::default();
    commands(party, SETUP, SETTLE);
    for (kind, position, label) in NEIGHBOURS {
        let summon = format!("summon {kind} {position} {{{STILL}}}");
        commands(party, &[BESIDE, &summon], SETTLE);
        lie_down(party, &hand, label);
        clear(party);
    }
    let summon = format!("summon zombie 47.5 -60 0.5 {{{STILL}}}");
    commands(party, &[BESIDE, "gamemode creative", &summon], SETTLE);
    lie_down(party, &hand, "a zombie beside a creative player");
    clear(party);
    commands(party, &[BESIDE, "gamemode survival", &summon, KILL], SETTLE);
    lie_down(party, &hand, "a zombie killed while the game is frozen");
    commands(party, DONE, SETTLE);
    party.leave(OPERATOR);
}

fn clear(party: &mut Party<'_>) {
    commands(party, &[KILL], SETTLE);
    commands(party, &[DEATH_TICKS], DYING);
}

fn lie_down(party: &mut Party<'_>, hand: &Sequence, label: &str) {
    party.step_for(
        OPERATOR,
        &format!("lies down beside {label}"),
        &[hand.click(MAIN_HAND, BED, Direction::Up, TOP)],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "gets up",
        &[play::player_command(ANY_ENTITY, PlayerAction::StopSleeping)],
        SETTLE,
    );
}
