use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play;

use super::join::Session;
use super::players::{OPERATOR, uuid_array};
use super::scenario::compare_scenarios;

const SETTLE: Duration = Duration::from_millis(1500);
const TILT_WAIT: Duration = Duration::from_millis(5500);
const SCENE: &[&str] = &[
    "gamerule random_tick_speed 0",
    "tp @s 0.5 -60 0.5 -90 0",
    "fill -2 -61 -16 44 -61 16 stone",
    "setblock 6 -60 0 target",
    "setblock 6 -60 2 target",
    "setblock 6 -60 -3 bell[attachment=floor,facing=east]",
    "setblock 6 -60 -6 amethyst_block",
    "setblock 6 -60 -9 candle",
    "setblock 6 -60 -12 campfire[lit=false]",
    "setblock 6 -61 6 end_stone",
    "setblock 6 -60 6 chorus_flower",
    "setblock 6 -60 8 decorated_pot",
    "setblock 6 -60 12 pointed_dripstone[vertical_direction=up,thickness=tip]",
    "setblock 6 -61 14 dirt",
    "setblock 6 -60 14 big_dripleaf",
    "setblock 40 -60 0 target",
    "setblock 5 -60 -16 stone",
    "setblock 5 -60 -11 stone",
    "setblock 5 -60 -15 tripwire_hook[facing=south,attached=true]",
    "setblock 5 -60 -12 tripwire_hook[facing=north,attached=true]",
    "fill 5 -60 -14 5 -60 -13 tripwire[attached=true,north=true,south=true]",
    "setblock 7 -60 24 stone",
    "setblock 6 -60 24 oak_button[face=wall,facing=west]",
    "setblock 7 -60 26 stone",
    "setblock 6 -60 26 stone_button[face=wall,facing=west]",
    "setblock 6 -61 28 stone",
    "setblock 6 -60 28 oak_pressure_plate",
    "setblock 9 -60 28 stone",
    "setblock 6 -61 30 stone",
    "setblock 6 -60 30 stone_pressure_plate",
    "setblock 9 -60 30 stone",
];
const RELEASE: &str = "setblock 6 -60 24 air";
const CLEANUP: &[&str] = &["kill @e[type=arrow]", "kill @e[type=trident]"];
const ADVENTURE: &[&str] = &[
    "gamemode adventure",
    "setblock 6 -61 18 end_stone",
    "setblock 6 -60 18 chorus_flower",
    "setblock 6 -60 20 decorated_pot",
    "setblock 6 -60 22 decorated_pot",
];
const ALLOWED: &str = r#",can_break:{blocks:"minecraft:chorus_flower"}"#;
const ITEM_ONLY: &str = r#",item:{id:"minecraft:arrow",count:1,components:{"minecraft:can_break":{blocks:"minecraft:decorated_pot"}}}"#;
const ADVENTURE_HITS: &[(&str, &str, &str, &str, &str, bool)] = &[
    (
        "an adventure snowball allowed to break chorus flowers breaks one",
        "snowball",
        "3.5 -59.5 18.5",
        SLOW,
        ALLOWED,
        true,
    ),
    (
        "an adventure snowball can't shatter the pot",
        "snowball",
        "3.5 -59.7 20.5",
        SLOW,
        "",
        true,
    ),
    (
        "an adventure arrow whose item may break pots still can't",
        "arrow",
        "3.5 -59.7 22.5",
        FAST,
        ITEM_ONLY,
        true,
    ),
];
const SLOW: &str = "0.5d";
const FAST: &str = "1.0d";
const BURNING: &str = ",Fire:100s";
const HITS: &[(&str, &str, &str, &str, &str, bool)] = &[
    (
        "powers the target fully",
        "snowball",
        "3.5 -59.5 0.5",
        SLOW,
        "",
        true,
    ),
    (
        "powers the other target off center for longer",
        "arrow",
        "3.5 -59.2 2.8",
        FAST,
        "",
        false,
    ),
    (
        "rings the bell",
        "snowball",
        "3.5 -59.5 -2.5",
        SLOW,
        "",
        true,
    ),
    (
        "chimes the amethyst",
        "snowball",
        "3.5 -59.5 -5.5",
        SLOW,
        "",
        false,
    ),
    (
        "lights the candle",
        "arrow",
        "3.5 -59.8 -8.5",
        FAST,
        BURNING,
        false,
    ),
    (
        "lights the campfire",
        "arrow",
        "3.5 -59.8 -11.5",
        FAST,
        BURNING,
        false,
    ),
    (
        "breaks the chorus flower",
        "snowball",
        "3.5 -59.5 6.5",
        SLOW,
        "",
        false,
    ),
    (
        "shatters the pot",
        "snowball",
        "3.5 -59.7 8.5",
        SLOW,
        "",
        false,
    ),
    (
        "breaks the dripstone",
        "trident",
        "3.5 -59.8 12.5",
        FAST,
        "",
        false,
    ),
    (
        "tilts the dripleaf",
        "snowball",
        "3.5 -59.2 14.5",
        SLOW,
        "",
        false,
    ),
    (
        "hits a far target for the bullseye",
        "snowball",
        "38.5 -59.5 0.5",
        SLOW,
        "",
        true,
    ),
    (
        "trips the tripwire",
        "arrow",
        "3.5 -59.9 -13.5",
        FAST,
        "",
        false,
    ),
    (
        "presses the wooden button",
        "arrow",
        "3.5 -59.5 24.5",
        FAST,
        "",
        false,
    ),
    (
        "leaves the stone button up",
        "arrow",
        "3.5 -59.5 26.5",
        FAST,
        "",
        false,
    ),
    (
        "presses the wooden plate on the way",
        "arrow",
        "3.5 -59.97 28.5",
        FAST,
        "",
        false,
    ),
    (
        "leaves the stone plate up",
        "arrow",
        "3.5 -59.97 30.5",
        FAST,
        "",
        false,
    ),
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "projectile-blocks",
        &[(OPERATOR, strike)],
    )
}

fn strike(session: &mut Session) {
    session.transcript.scattered_drops = true;
    for command in SCENE {
        session.step(
            &format!("/{command}"),
            &[play::chat_command(command)],
            SETTLE,
        );
    }
    shoot(session, HITS);
    session.step(
        &format!("/{RELEASE}"),
        &[play::chat_command(RELEASE)],
        SETTLE,
    );
    session.step(
        "waits for the dripleaf to tilt back",
        &[play::client_tick_end()],
        TILT_WAIT,
    );
    for command in ADVENTURE {
        session.step(
            &format!("/{command}"),
            &[play::chat_command(command)],
            SETTLE,
        );
    }
    shoot(session, ADVENTURE_HITS);
    for command in CLEANUP.iter().chain(&["gamemode survival"]) {
        session.step(
            &format!("/{command}"),
            &[play::chat_command(command)],
            SETTLE,
        );
    }
}

fn shoot(session: &mut Session, hits: &[(&str, &str, &str, &str, &str, bool)]) {
    let owner = format!(",Owner:{}", uuid_array(OPERATOR));
    for (label, kind, at, speed, extra, owned) in hits {
        let owner = if *owned { owner.as_str() } else { "" };
        let command =
            format!("summon {kind} {at} {{Motion:[{speed},0.0d,0.0d],NoGravity:1b{extra}{owner}}}");
        session.step(label, &[play::chat_command(&command)], SETTLE);
    }
}
