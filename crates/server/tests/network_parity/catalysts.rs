use std::net::SocketAddr;
use std::time::Duration;

use super::commands::run;
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

const SETTLING: Duration = Duration::from_secs(3);
const SETUP: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule mob_drops false",
    "tp @s -40 -60 0",
    "setblock -40 -60 8 sculk_catalyst",
    "setblock -40 -60 11 sculk_catalyst",
];
const FLOATING_PIG: &str = "summon pig -40 -55 6 {NoAI:1b,NoGravity:1b,Silent:1b}";
const FLOATING_PIGLET: &str = "summon pig -40 -55 6 {NoAI:1b,NoGravity:1b,Silent:1b,Age:-24000}";
const KILL: &str = "kill @e[type=pig]";
const ATTACK: &str = "damage @e[type=pig,limit=1] 20 minecraft:player_attack by @s";
const FAR_PIG: &str = "summon pig -40 -55 -20 {NoAI:1b,NoGravity:1b,Silent:1b}";

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "catalysts",
        &[(OPERATOR, bloom)],
    )
}

fn bloom(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    run(session, SETUP);
    session.listen("the catalysts settle", SETTLING);
    run(session, &[FLOATING_PIG, KILL]);
    session.listen(
        "the nearer catalyst blooms and its cursor fades in the air",
        SETTLING,
    );
    run(session, &[FLOATING_PIG, ATTACK]);
    session.listen(
        "a pig the operator kills feeds the catalyst and earns the advancement",
        SETTLING,
    );
    run(session, &[FLOATING_PIGLET, KILL]);
    session.listen(
        "a piglet gives no charge but still blooms the catalyst",
        SETTLING,
    );
    run(session, &[FAR_PIG, KILL]);
    session.listen("a pig out of reach blooms nothing", SETTLING);
}
