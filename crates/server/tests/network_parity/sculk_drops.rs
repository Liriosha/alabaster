use std::net::SocketAddr;

use super::commands::run;
use super::interaction::Sequence;
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

const TARGET: [i32; 3] = [-40, -60, 2];
const SETUP: &[&str] = &[
    "gamerule random_tick_speed 0",
    "tp @s -40 -60 0",
    "gamemode survival",
    "effect give @s haste infinite 255 true",
    "tick freeze",
];
const CLEAR_DROPS: &str = "kill @e[type=!player]";
const HOE: &str = "item replace entity @s weapon.mainhand with netherite_hoe";
const SILK_HOE: &str =
    "item replace entity @s weapon.mainhand with netherite_hoe[enchantments={silk_touch:1}]";
const BREAKS: [(&[&str], &str); 4] = [
    (
        &["setblock -40 -60 2 sculk_sensor", SILK_HOE],
        "takes a sculk sensor with Silk Touch",
    ),
    (
        &["setblock -40 -60 2 calibrated_sculk_sensor"],
        "takes a calibrated sensor with Silk Touch",
    ),
    (
        &["setblock -40 -60 2 sculk_shrieker"],
        "takes a shrieker with Silk Touch",
    ),
    (
        &[
            "gamerule block_drops false",
            "setblock -40 -60 2 sculk_shrieker",
            HOE,
        ],
        "mines a shrieker with drops off",
    ),
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "sculk-drops",
        &[(OPERATOR, mine)],
    )
}

fn mine(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    session.transcript.scattered_drops = true;
    let operator = Sequence::default();
    run(session, SETUP);
    for (commands, label) in BREAKS {
        run(session, commands);
        session.answered(label, &[operator.start(TARGET)]);
        run(session, &[CLEAR_DROPS]);
    }
}
