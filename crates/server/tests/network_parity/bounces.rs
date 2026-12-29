use std::net::SocketAddr;
use std::time::Duration;

use calcite_data::Direction;
use calcite_protocol::play::{self, MovePlayer};

use super::commands::{step_ticks_on_sync, synced_command};
use super::interaction::{MAIN_HAND, Sequence};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

const SETTLE: Duration = Duration::from_millis(1500);
const SUMMONED: Duration = Duration::from_millis(300);
const FALL_TICKS: u64 = 120;
const ROW: f64 = 10.5;
const SCENE: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule natural_health_regeneration false",
    "gamemode survival",
    "fill 0 -61 0 24 -61 20 stone",
    "setblock 2 -61 10 farmland",
    "setblock 5 -61 10 honey_block",
    "setblock 8 -60 10 pointed_dripstone[vertical_direction=up,thickness=tip]",
    "setblock 11 -61 10 slime_block",
    "setblock 2 -61 16 slime_block",
    "setblock 5 -61 16 red_bed[part=head,facing=south]",
    "setblock 8 -61 16 honey_block",
    "setblock 11 -61 16 powder_snow",
    "setblock 14 -60 16 pointed_dripstone[vertical_direction=up,thickness=tip]",
    "setblock 17 -61 16 hay_block",
    "setblock 20 -61 16 farmland",
    "setblock 23 -61 16 powder_snow",
    "setblock 26 -60 17 stone",
    "setblock 26 -60 16 shelf_mushroom[facing=north,age=1]",
];
const LANDINGS: &[(&str, f64, f64, f64)] = &[
    (
        "hops onto the farmland, tramples it and is lifted onto the dirt",
        2.5,
        -60.0625,
        3.0,
    ),
    ("hops onto honey", 5.5, -60.0625, 9.0),
    ("hops onto a stalagmite tip", 8.5, -59.3125, 2.0),
    ("hops onto slime", 11.5, -60.0, 4.0),
];
const STANDS: [i32; 8] = [2, 5, 8, 11, 14, 17, 20, 26];
const SHULKER: [i32; 3] = [12, -60, 6];
const OPENING_TICKS: u64 = 12;
const PUSHER: [i32; 3] = [30, -60, 6];
const LID_PUSHED: &str = r#"summon minecraft:item 13.3 -60 6.5 {Item:{id:"minecraft:egg",count:1},PickupDelay:32767s,Motion:[0.0d,0.0d,0.0d],UUID:[I;7,7,7,4],Tags:["faller"]}"#;
const FALLERS: &[&str] = &[
    r#"summon minecraft:item 8.5 -54 16.5 {Item:{id:"minecraft:apple",count:1},PickupDelay:32767s,Motion:[0.0d,0.0d,0.0d],UUID:[I;7,7,7,1],Tags:["faller"]}"#,
    r#"summon minecraft:minecart 5.5 -54 10.5 {Motion:[0.0d,0.0d,0.0d],UUID:[I;7,7,7,2],Tags:["faller"]}"#,
    r#"summon minecraft:item 13.25 -57 6.5 {Item:{id:"minecraft:stick",count:1},PickupDelay:32767s,Motion:[0.0d,0.0d,0.0d],UUID:[I;7,7,7,3],Tags:["faller"]}"#,
    r#"summon minecraft:item 23.5 -54 16.5 {Item:{id:"minecraft:apple",count:1},PickupDelay:32767s,Motion:[0.0d,0.0d,0.0d],UUID:[I;7,7,7,5],Tags:["faller"]}"#,
    r#"summon minecraft:falling_block 11.5 -54 16.5 {BlockState:{Name:"minecraft:sand"},Time:1,UUID:[I;7,7,7,6],Tags:["faller"]}"#,
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "bounces",
        &[(OPERATOR, bounce)],
    )
}

fn bounce(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    for command in SCENE {
        run(session, command);
    }
    for &(label, x, top, height) in LANDINGS {
        run(session, &format!("tp @s {x} {top} {ROW} 0 0"));
        let mut packets = moving([x, top + height, ROW], false).to_vec();
        packets.extend(moving([x, top, ROW], true));
        session.step(label, &packets, SETTLE);
    }
    run(session, "tp @s 12.5 -60 4.5 0 0");
    run(session, "tick freeze");
    let sync = STANDS.iter().fold(0, |_, x| {
        synced_command(
            session,
            &format!("summon armor_stand {x}.5 -54 16.5 {{Rotation:[0f,0f],Tags:[\"faller\"]}}"),
            SUMMONED,
        )
    });
    step_ticks_on_sync(session, sync + 1, FALL_TICKS);
    run(session, "kill @e[tag=faller]");
    fall_inert(session);
    run(session, "tick unfreeze");
}

fn fall_inert(session: &mut Session) {
    run(session, "setblock 12 -60 6 shulker_box[facing=east]");
    synced_command(session, LID_PUSHED, SUMMONED);
    session.step(
        "opens the shulker box",
        &[Sequence::default().click(MAIN_HAND, SHULKER, Direction::Up, [0.5, 1.0, 0.5])],
        SETTLE,
    );
    let sync = session.transcript.time_syncs + 1;
    step_ticks_on_sync(session, sync, OPENING_TICKS);
    run(session, "gamerule entity_drops false");
    let sync = FALLERS
        .iter()
        .fold(0, |_, faller| synced_command(session, faller, SUMMONED));
    step_ticks_on_sync(session, sync + 1, FALL_TICKS);
    for index in 1..=FALLERS.len() + 1 {
        run(
            session,
            &format!(
                r#"tellraw @s {{"nbt":"Pos","entity":"@e[nbt={{UUID:[I;7,7,7,{index}]}},limit=1]"}}"#
            ),
        );
    }
    run(session, "kill @e[tag=faller]");
    run(session, "gamerule entity_drops true");
    run(session, "setblock 30 -60 6 shulker_box[facing=east]");
    run(session, "tp @s 31.3 -60 6.5 90 0");
    session.step(
        "opens a shulker box in front of itself",
        &[Sequence::default().click(MAIN_HAND, PUSHER, Direction::East, [1.0, 0.5, 0.5])],
        SETTLE,
    );
    let sync = session.transcript.time_syncs + 1;
    step_ticks_on_sync(session, sync, OPENING_TICKS);
    run(session, r#"tellraw @s {"nbt":"Pos","entity":"@s"}"#);
}

fn moving(position: [f64; 3], on_ground: bool) -> [Vec<u8>; 2] {
    let movement = MovePlayer {
        position: Some(position),
        rotation: None,
        on_ground,
        horizontal_collision: false,
    };
    [play::move_player(&movement), play::client_tick_end()]
}

fn run(session: &mut Session, command: &str) {
    session.step(
        &format!("/{command}"),
        &[play::chat_command(command)],
        SETTLE,
    );
}
