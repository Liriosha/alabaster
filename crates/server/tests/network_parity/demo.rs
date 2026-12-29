use std::net::SocketAddr;
use std::path::Path;

use calcite_nbt::Tag;
use calcite_protocol::play;

use super::combat::sprint;
use super::datapacks::edit_level;
use super::interaction::{MAIN_HAND, Sequence, select};
use super::party::{Party, compare_parties};
use super::players::OPERATOR;

pub const GROUP: &str = "demo";
pub const DAYS_GROUP: &str = "demo-days";
pub const FROZEN: &[&str] = &["tick freeze"];
const DEMO_FLAG: &str = "--demo";
const ENDING_START: i64 = 115_500;
const FIRST_DAY_START: i64 = -4000;
const TO_WARNING: u32 = 2500;
const TO_END: u32 = 2700;
const REMINDER_WAIT: u32 = 150;
const PAST_AUTOSAVE: u32 = 1500;
const TO_DAY_MESSAGE: u32 = 4600;
const LOOK: [f32; 2] = [-90.0, 0.0];
const DUG: [i32; 3] = [42, -60, 0];
const KEPT: [i32; 3] = [42, -60, 1];
const BUILT_ON: [i32; 3] = [41, -61, 2];
const REFUSED_ON: [i32; 3] = [41, -61, -2];
const SETUP: &[&str] = &[
    "gamerule spawn_mobs false",
    "gamerule random_tick_speed 0",
    "gamemode creative",
    "tp @s 40.5 -60 0.5 -90 0",
    "setblock 42 -60 0 stone",
    "setblock 42 -60 1 stone",
    "clear",
    "item replace entity @s hotbar.0 with stone",
    "item replace entity @s hotbar.1 with iron_helmet",
    "item replace entity @s hotbar.2 with iron_chestplate",
];
const CHECKS: &[&str] = &[
    "execute if block 42 -60 1 stone",
    "execute if block 41 -60 -2 stone",
    "data get entity @s equipment",
];

pub fn arguments(group: &str) -> &'static [&'static str] {
    if [GROUP, DAYS_GROUP].contains(&group) {
        &[DEMO_FLAG, "nogui"]
    } else {
        &["nogui"]
    }
}

pub fn prepare_world(group: &str, world: &Path) {
    let start = match group {
        GROUP => ENDING_START,
        DAYS_GROUP => FIRST_DAY_START,
        _ => return,
    };
    edit_level(world, |data| {
        data.insert("Time".to_owned(), Tag::Long(start));
    });
}

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), GROUP, ending)
}

pub fn compare_days(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), DAYS_GROUP, first_day)
}

fn command(party: &mut Party, command: &str) {
    party.step(
        OPERATOR,
        &format!("/{command}"),
        &[play::chat_command(command)],
    );
}

fn ending(party: &mut Party) {
    party.join(OPERATOR);
    party.session(OPERATOR).transcript.confirm_teleports = true;
    for line in SETUP {
        command(party, line);
    }
    let hand = Sequence::default();
    sprint(party, TO_WARNING);
    party.step(OPERATOR, "digs during the demo", &[hand.start(DUG)]);
    party.step(OPERATOR, "takes the stone", &[select(0)]);
    party.step(
        OPERATOR,
        "builds during the demo",
        &[hand.place_on_top(BUILT_ON)],
    );
    party.step(OPERATOR, "takes the helmet", &[select(1)]);
    party.step(
        OPERATOR,
        "wears it during the demo",
        &[hand.use_item(MAIN_HAND, LOOK)],
    );
    sprint(party, TO_END);
    party.step(OPERATOR, "digs after the demo ended", &[hand.start(KEPT)]);
    party.step(OPERATOR, "stops digging", &[hand.stop(KEPT)]);
    party.step(OPERATOR, "gives up digging", &[hand.abort(KEPT)]);
    party.step(OPERATOR, "takes the stone again", &[select(0)]);
    party.step(
        OPERATOR,
        "builds after the demo ended",
        &[hand.place_on_top(REFUSED_ON)],
    );
    party.step(OPERATOR, "takes the chestplate", &[select(2)]);
    party.step(
        OPERATOR,
        "wears it after the demo ended",
        &[hand.use_item(MAIN_HAND, LOOK)],
    );
    sprint(party, REMINDER_WAIT);
    party.step(
        OPERATOR,
        "wears it once reminded again",
        &[hand.use_item(MAIN_HAND, LOOK)],
    );
    party.step(OPERATOR, "takes the stone once more", &[select(0)]);
    party.step(
        OPERATOR,
        "builds right after the reminder",
        &[hand.place_on_top(REFUSED_ON)],
    );
    for line in CHECKS {
        command(party, line);
    }
    sprint(party, PAST_AUTOSAVE);
    party.leave(OPERATOR);
}

fn first_day(party: &mut Party) {
    party.join(OPERATOR);
    sprint(party, TO_DAY_MESSAGE);
    party.leave(OPERATOR);
}
