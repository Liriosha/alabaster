use std::net::SocketAddr;
use std::time::Duration;

use super::commands;
use super::interaction::Sequence;
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

pub const GROUP: &str = "adventure-predicates";
const SETTLE: Duration = Duration::from_millis(1000);
const SAYS_A: [i32; 3] = [2, -60, -1];
const SAYS_B: [i32; 3] = [2, -60, 1];
const SAYS_B_TOO: [i32; 3] = [3, -60, 0];
const FACES_EAST: [i32; 3] = [3, -60, -1];
const FACES_SOUTH: [i32; 3] = [3, -60, 1];
const THIN_SNOW: [i32; 3] = [2, -60, -2];
const SNOW: [i32; 3] = [2, -60, 2];
const THICK_SNOW: [i32; 3] = [3, -60, 2];

const SCENE: &[&str] = &[
    "gamerule random_tick_speed 0",
    "tp @s 0.5 -60 0.5 -90 0",
    r#"setblock 2 -60 -1 command_block{Command:"say a"}"#,
    r#"setblock 2 -60 1 command_block{Command:"say b"}"#,
    r#"setblock 3 -60 0 command_block{Command:"say b"}"#,
    "setblock 3 -60 -1 command_block[facing=east]",
    "setblock 3 -60 1 command_block[facing=south]",
    "setblock 2 -60 -2 snow[layers=2]",
    "setblock 2 -60 2 snow[layers=4]",
    "setblock 3 -60 2 snow[layers=6]",
    "gamemode adventure",
];
const RANGED: &[&str] = &[
    r#"item replace entity @s weapon.mainhand with stone[can_place_on={blocks:"snow",state:{layers:{min:"3",max:"5"}}}] 16"#,
];
const PADDED: &[&str] = &[
    r#"item replace entity @s weapon.mainhand with stone[can_place_on={blocks:"snow",state:{layers:"06"}}] 16"#,
];
const ON_SNOW: &[&str] = &[
    "execute if block 2 -59 -2 stone",
    "execute if block 2 -59 2 stone",
    "execute if block 3 -59 2 stone",
];
const FACING: &[&str] = &[
    r#"item replace entity @s weapon.mainhand with stone[can_place_on={blocks:"command_block",state:{facing:{min:"north",max:"south"}}}] 16"#,
];
const ON_FACING: &[&str] = &[
    "execute if block 3 -59 -1 stone",
    "execute if block 3 -59 1 stone",
];
const SAYING_B: &[&str] = &[
    r#"item replace entity @s weapon.mainhand with stone[can_place_on={blocks:"command_block",nbt:{Command:"say b"}}] 16"#,
];
const ON_SAYING: &[&str] = &[
    "execute if block 2 -59 -1 stone",
    "execute if block 2 -59 1 stone",
    "execute if block 3 -59 0 stone",
];
const UNCOVERED: &[&str] = &["setblock 2 -59 1 air", "setblock 3 -59 0 air"];
const AT_Z_ONE: &[&str] = &[
    r#"item replace entity @s weapon.mainhand with stone[can_place_on={blocks:"command_block",nbt:{z:1}}] 16"#,
];
const TAGGED: &[&str] = &[
    r##"item replace entity @s weapon.mainhand with stone[can_place_on={blocks:"#soft:layers"}] 16"##,
];
const DONE: &[&str] = &["clear @s", "gamemode survival"];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        GROUP,
        &[(OPERATOR, restricted)],
    )
}

fn restricted(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    commands::run(session, SCENE);
    let hand = Sequence::default();
    let places = |session: &mut Session, label: &str, on: [i32; 3]| {
        session.step(label, &[hand.place_on_top(on)], SETTLE)
    };
    commands::run(session, RANGED);
    places(session, "places on snow below the range", THIN_SNOW);
    places(session, "places on snow inside the range", SNOW);
    places(session, "places on snow above the range", THICK_SNOW);
    commands::run(session, ON_SNOW);
    commands::run(session, PADDED);
    places(
        session,
        "places on snow named with a padded number",
        THICK_SNOW,
    );
    commands::run(session, ON_SNOW);
    commands::run(session, FACING);
    places(
        session,
        "places on a block facing past the range",
        FACES_EAST,
    );
    places(
        session,
        "places on a block facing the end of the range",
        FACES_SOUTH,
    );
    commands::run(session, ON_FACING);
    commands::run(session, SAYING_B);
    places(session, "places on a block with other data", SAYS_A);
    places(
        session,
        "places on a matching block after a refusal",
        SAYS_B,
    );
    places(session, "places on another kind of block", THIN_SNOW);
    places(session, "places on the matching block again", SAYS_B);
    places(session, "places on the block with other data again", SAYS_A);
    places(session, "places on a second matching block", SAYS_B_TOO);
    commands::run(session, ON_SAYING);
    commands::run(session, UNCOVERED);
    commands::run(session, AT_Z_ONE);
    places(session, "places on the block at the position", SAYS_B);
    places(session, "places on its twin elsewhere", SAYS_B_TOO);
    commands::run(session, ON_SAYING);
    commands::run(session, TAGGED);
    places(session, "places on a block in a data pack tag", THIN_SNOW);
    commands::run(session, ON_SNOW);
    commands::run(session, DONE);
}
