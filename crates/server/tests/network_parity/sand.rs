use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play;

use super::commands::run;
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

const SETUP: &[&str] = &["gamerule random_tick_speed 0", "gamerule block_drops false"];

const FALLS: &[&str] = &[
    "setblock 64 -57 30 sand",
    "setblock 66 -59 30 stone",
    "setblock 66 -58 30 gravel",
    "setblock 66 -59 30 air",
    "setblock 68 -55 30 dragon_egg",
    "fill 64 -60 34 64 -58 34 stone",
    "setblock 64 -57 34 red_sand",
    "setblock 64 -56 34 sand",
    "fill 64 -60 34 64 -58 34 air",
    "setblock 66 -60 34 short_grass",
    "setblock 66 -57 34 gravel",
];

const CONCRETE: &[&str] = &[
    "setblock 70 -60 30 water",
    "setblock 71 -60 30 white_concrete_powder",
    "setblock 73 -60 30 lime_concrete_powder",
    "setblock 73 -59 30 water",
    "setblock 75 -60 30 red_concrete_powder",
    "setblock 75 -61 30 water",
    "setblock 75 -60 31 glass",
];

const LANDING_WAIT: Duration = Duration::from_millis(3000);
const LANDINGS: &[&str] = &[
    "setblock 77 -60 30 water",
    "setblock 77 -56 30 white_concrete_powder",
    "fill 79 -60 30 79 -59 30 water",
    "setblock 79 -55 30 lime_concrete_powder",
];

const ANVILS: &[&str] = &[
    "summon pig 90.9 -60 40.5 {NoAI:1b,Silent:1b,UUID:[I;5,6,7,8],attributes:[{id:\"minecraft:max_health\",base:100.0d}],Health:100.0f}",
    "setblock 90 -39 40 anvil[facing=north]",
    "summon falling_block 92.5 -58 40.5 {BlockState:\"minecraft:barrel\",Time:1,TileEntityData:{Items:[{Slot:0b,id:\"minecraft:stone\",count:3}],CustomName:\"Fallen\"}}",
];
const ANVIL_READS: &[&str] = &[
    "data get entity @e[type=pig,limit=1] Health",
    "execute if block 90 -60 40 minecraft:chipped_anvil[facing=north] run tellraw @s \"cracked\"",
    "data get block 92 -60 40",
    "gamerule mob_drops false",
    "kill @e[type=pig]",
];

const FROZEN: &[&str] = &[
    "tick freeze",
    "setblock 72 -55 34 red_sand",
    "setblock 74 -55 34 dragon_egg",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "sand",
        &[(OPERATOR, drop_sand)],
    )
}

fn drop_sand(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    run(session, SETUP);
    run(session, FALLS);
    run(session, CONCRETE);
    run(session, LANDINGS);
    session.step(
        "lets the powder land",
        &[play::client_tick_end()],
        LANDING_WAIT,
    );
    run(
        session,
        &[
            "execute if block 77 -60 30 minecraft:white_concrete run tellraw @s \"set in the puddle\"",
            "execute if block 79 -59 30 minecraft:lime_concrete run tellraw @s \"set in the pool\"",
        ],
    );
    run(session, ANVILS);
    session.step(
        "lets the anvil land",
        &[play::client_tick_end()],
        LANDING_WAIT,
    );
    run(session, ANVIL_READS);
    run(session, FROZEN);
}
