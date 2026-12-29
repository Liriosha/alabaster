use std::time::Duration;

use calcite_protocol::play;

use super::combat::command;
use super::igniting::STOKER;
use super::interaction::{Sequence, select};
use super::party::Party;
use super::players::OPERATOR;
use super::sight::moving;

const FRAMES: [&str; 5] = [
    "fill -1 -60 -12 1 -60 -12 end_portal_frame[facing=south,eye=true]",
    "fill -1 -60 -8 1 -60 -8 end_portal_frame[facing=north,eye=true]",
    "fill -2 -60 -11 -2 -60 -9 end_portal_frame[facing=east,eye=true]",
    "fill 2 -60 -11 2 -60 -9 end_portal_frame[facing=west,eye=true]",
    "setblock 0 -60 -8 end_portal_frame[facing=north]",
];
const EYE: &str = "item replace entity Stoker hotbar.3 with ender_eye";
const TO_FRAME: &str = "tp Stoker 0.5 -60 -6.5 180 0";
const EXIT_PORTAL: &str = "execute in minecraft:the_end run setblock 102 49 0 end_portal";
const BESIDE_EXIT: [&str; 4] = [
    "effect give Stoker speed infinite 0 true",
    "execute in minecraft:the_end run fill 103 49 0 103 50 0 air",
    "execute in minecraft:the_end run setblock 103 48 0 obsidian",
    r#"execute in minecraft:the_end run summon item 103.4 49 0.5 {Item:{id:"minecraft:stick"},UUID:[I;25,26,27,28]}"#,
];
const EYE_SLOT: i16 = 3;
const LAST_FRAME: [i32; 3] = [0, -60, -8];
const IN_PORTAL: [f64; 3] = [0.5, -60.0, -9.5];
const IN_EXIT_PORTAL: [f64; 3] = [102.5, 49.0, 0.5];
const PERFORM_RESPAWN: i32 = 0;
const ARRIVAL: Duration = Duration::from_secs(3);
const COOLDOWN_PASS: Duration = Duration::from_secs(1);

pub fn travel(party: &mut Party<'_>) {
    for line in FRAMES {
        command(party, OPERATOR, &[line]);
    }
    command(party, OPERATOR, &[EYE]);
    command(party, OPERATOR, &[TO_FRAME]);
    let stoker = Sequence::default();
    party.step(
        STOKER,
        "fills the last frame",
        &[select(EYE_SLOT), stoker.place_on_top(LAST_FRAME)],
    );
    party.step_for(
        STOKER,
        "steps into the end portal",
        &moving(Some(IN_PORTAL), None, true),
        ARRIVAL,
    );
    command(party, OPERATOR, &[EXIT_PORTAL]);
    for line in BESIDE_EXIT {
        command(party, OPERATOR, &[line]);
    }
    party.step_for(
        STOKER,
        "walks into the End's portal",
        &moving(Some(IN_EXIT_PORTAL), None, true),
        ARRIVAL,
    );
    party.step_for(
        STOKER,
        "skips the credits",
        &[play::client_command(PERFORM_RESPAWN)],
        ARRIVAL,
    );
    command(party, OPERATOR, &["effect clear Stoker"]);
    command(party, OPERATOR, &[TO_FRAME]);
    party.step_for(
        STOKER,
        "steps into the end portal again",
        &moving(Some(IN_PORTAL), None, true),
        ARRIVAL,
    );
    party.step_for(STOKER, "waits out its portal cooldown", &[], COOLDOWN_PASS);
    party.step_for(
        STOKER,
        "leaves the End through its portal",
        &moving(Some(IN_EXIT_PORTAL), None, true),
        ARRIVAL,
    );
}
