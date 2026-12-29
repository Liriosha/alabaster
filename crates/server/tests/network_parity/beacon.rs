use std::net::SocketAddr;
use std::time::Duration;

use calcite_data::Direction;
use calcite_data::effect_ids::{REGENERATION, SPEED};
use calcite_protocol::play::{self, ClickInput, MovePlayer};

use super::clicks::{Click, click, container_clicks};
use super::commands::{run, step_ticks_at_once};
use super::interaction::{MAIN_HAND, Sequence};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;
use super::waits::STEP;
use ClickInput::{Pickup, QuickMove};

const BEACON: [i32; 3] = [2, -60, 0];
const SIDE: [f32; 3] = [0.0, 0.5, 0.5];
const PULSE: u64 = 80;
const UNLOAD: Duration = Duration::from_secs(3);
const ASIDE: [f64; 3] = [0.75, -60.0, 0.5];

const SETUP: &[&str] = &[
    "tp @s 0.5 -60 0.5 -90 0",
    "tick freeze",
    "fill 1 -61 -1 3 -61 1 iron_block",
    "fill 0 -62 -2 4 -62 2 iron_block",
    "fill -1 -63 -3 5 -63 3 gold_block",
    "fill -2 -64 -4 6 -64 4 emerald_block",
    r#"setblock 2 -60 0 beacon{CustomName:"Lighthouse",primary_effect:"minecraft:strength",secondary_effect:"minecraft:poison"}"#,
    "clear",
    "item replace entity @s inventory.0 with iron_ingot 3",
    "item replace entity @s inventory.1 with diamond",
    "item replace entity @s inventory.2 with stick",
    "item replace entity @s hotbar.0 with emerald 2",
];

const PAYING: &[Click] = &[
    click(
        "shifts a stick at the payment slot",
        3,
        0,
        QuickMove,
        &[],
        "",
    ),
    click(
        "shifts the iron stack to the hotbar",
        1,
        0,
        QuickMove,
        &[],
        "",
    ),
    click(
        "shifts the diamond into the payment slot",
        2,
        0,
        QuickMove,
        &[],
        "",
    ),
];

const REPAYING: &[Click] = &[
    click("picks up the emeralds", 28, 0, Pickup, &[], ""),
    click("puts one emerald in", 0, 1, Pickup, &[], ""),
    click("puts the rest back", 28, 0, Pickup, &[], ""),
];

const LEAVING: &[Click] = &[
    click("picks up the iron", 29, 0, Pickup, &[], ""),
    click("puts one iron in", 0, 1, Pickup, &[], ""),
    click("puts the rest back", 29, 0, Pickup, &[], ""),
];

fn open(session: &mut Session, hand: &Sequence, label: &str) {
    session.step(
        label,
        &[hand.click(MAIN_HAND, BEACON, Direction::West, SIDE)],
        STEP,
    );
}

fn close(session: &mut Session, label: &str) {
    let container = session.transcript.container;
    session.step(label, &[play::container_close(container)], STEP);
}

fn power(session: &mut Session, label: &str, primary: Option<usize>, secondary: Option<usize>) {
    let id = |effect: Option<usize>| effect.map(|effect| effect as i32);
    session.step(label, &[play::set_beacon(id(primary), id(secondary))], STEP);
}

fn lighthouse(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    session.transcript.scattered_drops = true;
    run(session, SETUP);
    let hand = Sequence::default();
    step_ticks_at_once(session, PULSE);
    run(session, &["data get block 2 -60 0", "effect clear @s"]);
    open(session, &hand, "opens the beacon");
    container_clicks(session, PAYING);
    power(
        session,
        "chooses speed and regeneration",
        Some(SPEED),
        Some(REGENERATION),
    );
    step_ticks_at_once(session, PULSE);
    run(session, &["effect clear @s"]);
    container_clicks(session, REPAYING);
    power(session, "chooses speed twice", Some(SPEED), Some(SPEED));
    step_ticks_at_once(session, PULSE);
    run(session, &["effect clear @s"]);
    container_clicks(session, LEAVING);
    close(session, "closes the beacon with a payment inside");
    run(
        session,
        &["data get block 2 -60 0", "setblock 2 -59 0 stone"],
    );
    step_ticks_at_once(session, PULSE);
    run(
        session,
        &["fill 1 -61 -1 3 -61 1 dirt", "setblock 2 -59 0 glass"],
    );
    step_ticks_at_once(session, PULSE);
    run(
        session,
        &["data get block 2 -60 0", "fill 1 -61 -1 3 -61 1 iron_block"],
    );
    step_ticks_at_once(session, PULSE);
    run(
        session,
        &[
            "setblock 2 -60 0 air",
            "effect clear @s",
            "setblock 2 -60 0 beacon",
        ],
    );
    step_ticks_at_once(session, PULSE);
    run(session, &["effect clear @s", "setblock 3 -60 3 stone"]);
    open(session, &hand, "opens the new beacon");
    container_clicks(session, REPAYING);
    power(
        session,
        "chooses regeneration as the primary power",
        Some(REGENERATION),
        None,
    );
}

fn pauper(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    open(
        session,
        &Sequence::default(),
        "opens the beacon without a payment",
    );
    power(session, "chooses speed without paying", Some(SPEED), None);
}

fn unloader(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    run(
        session,
        &[
            "gamerule spectators_generate_chunks false",
            "setblock 4 -60 3 jukebox",
            "kill @e[type=item]",
            "setblock 2 -59 0 stone",
        ],
    );
    step_ticks_at_once(session, PULSE);
    run(session, &["tick unfreeze"]);
    run(session, &["gamemode spectator"]);
    let aside = MovePlayer {
        position: Some(ASIDE),
        rotation: None,
        on_ground: false,
        horizontal_collision: false,
    };
    session.step(
        "moves aside as a spectator",
        &[play::move_player(&aside), play::client_tick_end()],
        UNLOAD,
    );
    run(
        session,
        &[
            "execute if loaded 2 -60 0",
            "gamerule spectators_generate_chunks true",
        ],
    );
}

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "beacon",
        &[
            (OPERATOR, lighthouse),
            (OPERATOR, pauper),
            (OPERATOR, unloader),
        ],
    )
}
