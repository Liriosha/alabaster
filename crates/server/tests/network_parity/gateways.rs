use std::time::Duration;

use super::combat::command;
use super::igniting::STOKER;
use super::party::Party;
use super::players::OPERATOR;
use super::sight::moving;

const GATEWAYS: [&str; 2] = [
    "setblock 6 -60 -13 end_gateway{exit_portal:[I;6,-60,-20],ExactTeleport:1b}",
    "setblock 10 -60 -13 end_gateway{exit_portal:[I;10,-60,-20]}",
];
const GATEWAYS_GONE: [&str; 2] = ["setblock 6 -60 -13 air", "setblock 10 -60 -13 air"];
const TO_GATEWAYS: &str = "tp Stoker 6.5 -60 -10.5 180 0";
const IN_EXACT_GATEWAY: [f64; 3] = [6.5, -60.0, -12.5];
const BESIDE_GATEWAY: [f64; 3] = [10.5, -60.0, -11.5];
const IN_GATEWAY: [f64; 3] = [10.5, -60.0, -12.5];
const COOLDOWN_PASS: Duration = Duration::from_secs(1);
const LANDING: [&str; 2] = [
    "execute in minecraft:the_end run fill -97 79 55 -91 79 59 obsidian",
    "execute in minecraft:the_end run setblock -94 80 57 end_gateway",
];
const TO_LANDING: &str = "execute in minecraft:the_end run tp Stoker -92.5 80 57.5 90 0";
const IN_VOID_GATEWAY: [f64; 3] = [-93.5, 80.0, 57.5];
const GATEWAYS_LEFT: [&str; 2] = [
    "execute in minecraft:the_end run setblock -94 80 57 air",
    "execute in minecraft:the_end run setblock -1098 85 661 air",
];
const ARRIVAL: Duration = Duration::from_secs(3);

pub fn travel(party: &mut Party<'_>) {
    for line in GATEWAYS {
        command(party, OPERATOR, &[line]);
    }
    command(party, OPERATOR, &[TO_GATEWAYS]);
    party.step_for(
        STOKER,
        "steps into an exact gateway",
        &moving(Some(IN_EXACT_GATEWAY), None, true),
        COOLDOWN_PASS,
    );
    party.step_for(
        STOKER,
        "walks up to a gateway",
        &moving(Some(BESIDE_GATEWAY), None, true),
        COOLDOWN_PASS,
    );
    party.step_for(
        STOKER,
        "steps into the gateway",
        &moving(Some(IN_GATEWAY), None, true),
        COOLDOWN_PASS,
    );
    for line in GATEWAYS_GONE {
        command(party, OPERATOR, &[line]);
    }
}

pub fn to_new_island(party: &mut Party<'_>) {
    command(party, OPERATOR, &[LANDING[0]]);
    command(party, OPERATOR, &[TO_LANDING]);
    party.step_for(STOKER, "arrives on a platform in the void", &[], ARRIVAL);
    command(party, OPERATOR, &[LANDING[1]]);
    party.step_for(
        STOKER,
        "steps into it and lands on a new island",
        &moving(Some(IN_VOID_GATEWAY), None, true),
        ARRIVAL,
    );
    for line in GATEWAYS_LEFT {
        command(party, OPERATOR, &[line]);
    }
}
