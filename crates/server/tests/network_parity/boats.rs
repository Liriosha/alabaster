use std::net::SocketAddr;
use std::time::Duration;

use calcite_data::registry;
use calcite_protocol::play::{self, MoveVehicle, UseItemRequest};

use super::commands::{self, step_ticks};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scattered_scenarios;
use super::sight::punch;

const SETTLE: Duration = Duration::from_millis(1500);
const ENTITY_TYPES: &str = "minecraft:entity_type";
const SAVED: &[&str] = &[
    "Pos",
    "Motion",
    "Rotation",
    "OnGround",
    "fall_distance",
    "Passengers[0].id",
];
const FALL_TICKS: u64 = 30;
const SLIDE_TICKS: u64 = 20;
const BUBBLE_TICKS: u64 = 62;
const DRIVE: [[f64; 3]; 3] = [[6.6, -60.5, 0.7], [6.8, -60.5, 0.9], [7.0, -60.5, 1.1]];

const SETUP: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamemode survival",
    "tp @s 0.5 -60 0.5 0 0",
    "tick freeze",
    "fill 2 -63 -4 12 -61 4 minecraft:water",
    "fill -12 -61 -4 -3 -61 4 minecraft:blue_ice",
    "fill 14 -63 -1 16 -61 1 minecraft:water",
    "setblock 15 -64 0 minecraft:soul_sand",
    "fill 15 -63 0 15 -61 0 minecraft:bubble_column[drag=false]",
];
const HEARD_TICKS: u64 = 4;
const DESTROY_LISTENER: &[&str] = &[
    "setblock 10 -60 5 minecraft:redstone_block",
    "fill 10 -60 6 10 -60 9 minecraft:redstone_wire",
    "setblock 10 -60 10 minecraft:calibrated_sculk_sensor[facing=south]",
];
const WATERED_CHUNKS: [[i32; 2]; 4] = [[8, -8], [8, 8], [24, -8], [24, 8]];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scattered_scenarios((vanilla, None), (ours, None), "boats", &[(OPERATOR, boats)])
}

fn type_id(name: &str) -> i32 {
    registry(ENTITY_TYPES)
        .and_then(|types| types.id_of(name))
        .expect("vanilla has the type") as i32
}

pub(super) fn run(session: &mut Session, command: &str) {
    commands::run(session, &[command]);
}

pub(super) fn summon(session: &mut Session, kind: &str, rest: &str) -> i32 {
    run(session, &format!("summon minecraft:{kind} {rest}"));
    let kind = type_id(&format!("minecraft:{kind}"));
    session
        .transcript
        .spawned
        .iter()
        .rev()
        .find(|(_, spawned)| *spawned == kind)
        .map(|(id, _)| *id)
        .expect("the boat was summoned")
}

fn bobbing(session: &mut Session, kind: &str, rest: &str) -> i32 {
    let boat = summon(session, kind, rest);
    session.transcript.hidden_movers.push(boat);
    boat
}

fn show_saved(session: &mut Session, selector: &str) {
    for key in SAVED {
        run(
            session,
            &format!(r#"tellraw @s {{"nbt":"{key}","entity":"{selector}"}}"#),
        );
    }
}

pub(super) fn use_on(target: i32, secondary: bool) -> Vec<u8> {
    play::interact(&play::InteractRequest {
        entity: target,
        hand: 0,
        location: [0.0, 0.3, 0.0],
        secondary,
    })
}

fn drive(position: [f64; 3]) -> Vec<u8> {
    play::move_vehicle(&MoveVehicle {
        position,
        rotation: [30.0, 0.0],
        on_ground: false,
    })
}

fn boats(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    for command in SETUP {
        run(session, command);
    }
    floating(session);
    drifting(session);
    sliding(session);
    breaking(session);
    riding(session);
    boarding(session);
    bubbling(session);
    placing(session);
    dispensing(session);
    super::chest_boats::chests(session);
    run(session, "kill @e[type=item]");
    resave_watered_chunks(session);
    run(session, "tick unfreeze");
}

fn resave_watered_chunks(session: &mut Session) {
    for [x, z] in WATERED_CHUNKS {
        run(session, &format!("setblock {x} -64 {z} minecraft:obsidian"));
        run(session, &format!("setblock {x} -64 {z} minecraft:bedrock"));
    }
}

fn floating(session: &mut Session) {
    bobbing(session, "oak_boat", r#"6.5 -57 0.5 {Tags:["dropped"]}"#);
    for _ in 0..FALL_TICKS {
        step_ticks(session, 1);
        run(
            session,
            r#"tellraw @s [{"nbt":"Pos[1]","entity":"@e[tag=dropped,limit=1]"},{"nbt":"Motion[1]","entity":"@e[tag=dropped,limit=1]"}]"#,
        );
    }
    show_saved(session, "@e[tag=dropped,limit=1]");
    bobbing(
        session,
        "bamboo_raft",
        r#"9.5 -62.5 -2.5 {Tags:["sunk"],Rotation:[45f,0f]}"#,
    );
    step_ticks(session, 3);
    show_saved(session, "@e[tag=sunk,limit=1]");
    step_ticks(session, FALL_TICKS);
    show_saved(session, "@e[tag=sunk,limit=1]");
    run(session, "kill @e[tag=dropped]");
    run(session, "kill @e[tag=sunk]");
    run(session, "kill @e[type=item]");
}

fn drifting(session: &mut Session) {
    run(session, "gamerule block_drops false");
    run(session, "setblock 10 -60 3 minecraft:lily_pad");
    for command in DESTROY_LISTENER {
        run(session, command);
    }
    bobbing(
        session,
        "oak_boat",
        r#"8.5 -60.4 3.5 {Tags:["drifter"],Motion:[0.4d,0d,0d],UUID:[I;7,7,7,1]}"#,
    );
    step_ticks(session, HEARD_TICKS);
    run(session, "data get block 10 -60 10 listener");
    step_ticks(session, SLIDE_TICKS - HEARD_TICKS);
    show_saved(session, "@e[tag=drifter,limit=1]");
    run(session, "kill @e[tag=drifter]");
    run(session, "fill 10 -60 5 10 -60 10 minecraft:air");
    run(session, "kill @e[type=item]");
    run(session, "gamerule block_drops true");
}

fn sliding(session: &mut Session) {
    summon(
        session,
        "birch_boat",
        r#"-5.5 -60 0.5 {Tags:["iced"],Motion:[-0.6d,0d,0.1d]}"#,
    );
    bobbing(
        session,
        "spruce_boat",
        r#"0.5 -60 -3.5 {Tags:["grassed"],Motion:[0.4d,0d,0d]}"#,
    );
    step_ticks(session, SLIDE_TICKS);
    show_saved(session, "@e[tag=iced,limit=1]");
    show_saved(session, "@e[tag=grassed,limit=1]");
    run(session, "kill @e[tag=iced]");
    run(session, "kill @e[tag=grassed]");
    run(session, "kill @e[type=item]");
}

fn breaking(session: &mut Session) {
    let boat = summon(session, "oak_boat", r#"0.5 -60 2.5 {CustomName:"Dinghy"}"#);
    for hit in 0..5 {
        session.step(
            &format!("punches the boat ({hit})"),
            &[play::attack(boat), punch()],
            SETTLE,
        );
    }
    run(
        session,
        r#"tellraw @s {"nbt":"Item","entity":"@e[type=item,limit=1,sort=nearest]"}"#,
    );
    run(session, "kill @e[type=item]");
    run(session, "gamemode creative");
    let boat = summon(session, "mangrove_boat", "0.5 -60 2.5");
    session.step(
        "breaks a boat in creative",
        &[play::attack(boat), punch()],
        SETTLE,
    );
    run(session, "gamemode survival");
}

fn riding(session: &mut Session) {
    run(session, "tp @s 4.5 -60 0.5 270 0");
    let boat = bobbing(
        session,
        "oak_boat",
        r#"6.5 -60.5 0.5 {Tags:["ridden"],Rotation:[270f,0f],Silent:1b}"#,
    );
    session.step("can't board while sneaking", &[use_on(boat, true)], SETTLE);
    session.step("boards the boat", &[use_on(boat, false)], SETTLE);
    session.step("uses its own boat again", &[use_on(boat, false)], SETTLE);
    session.step("paddles", &[play::paddle_boat(true, true)], SETTLE);
    step_ticks(session, 3);
    for (index, spot) in DRIVE.iter().enumerate() {
        session.step(
            &format!("drives the boat ({index})"),
            &[drive(*spot)],
            SETTLE,
        );
    }
    session.step("stops paddling", &[play::paddle_boat(false, false)], SETTLE);
    step_ticks(session, 2);
    show_saved(session, "@e[tag=ridden,limit=1]");
    session.step("sneaks off", &[play::player_input(true)], SETTLE);
    session.step("stands up", &[play::player_input(false)], SETTLE);
    show_saved(session, "@e[tag=ridden,limit=1]");
    step_ticks(session, 2);
    show_saved(session, "@e[tag=ridden,limit=1]");
    run(session, "kill @e[tag=ridden]");
    run(session, "kill @e[type=item]");
    run(session, "tp @s 0.5 -60 0.5 0 0");
}

fn boarding(session: &mut Session) {
    summon(session, "acacia_boat", r#"-0.5 -60 -1.5 {Tags:["empty"]}"#);
    summon(
        session,
        "pig",
        r#"-0.5 -60 3.5 {NoAI:1b,Silent:1b,UUID:[I;5,6,7,8],Tags:["boarder"],DeathLootTable:"minecraft:empty"}"#,
    );
    step_ticks(session, 1);
    run(session, "tp @e[tag=boarder] -0.5 -60 -0.6");
    step_ticks(session, 2);
    run(
        session,
        r#"execute as @e[tag=boarder] on vehicle run tellraw @a {"text":"aboard"}"#,
    );
    show_saved(session, "@e[tag=empty,limit=1]");
    run(
        session,
        r#"tellraw @s {"nbt":"Rotation","entity":"@e[tag=boarder,limit=1]"}"#,
    );
    run(session, "kill @e[tag=boarder]");
    run(session, "kill @e[tag=empty]");
    run(session, "kill @e[type=item]");
}

fn placing(session: &mut Session) {
    run(
        session,
        "item replace entity @s weapon.mainhand with minecraft:cherry_boat 2",
    );
    run(session, "tp @s 4.5 -60 0.5 270 40");
    let looked = |sequence: i32, pitch: f32| {
        play::use_item(&UseItemRequest {
            hand: 0,
            sequence,
            yaw: 270.0,
            pitch,
        })
    };
    session.step("can't place a boat at the sky", &[looked(1, -60.0)], SETTLE);
    session.step("places a boat on the water", &[looked(2, 40.0)], SETTLE);
    show_saved(session, "@e[type=cherry_boat,limit=1]");
    session.step(
        "can't place a boat inside another",
        &[looked(3, 40.0)],
        SETTLE,
    );
    run(session, "kill @e[type=cherry_boat]");
    run(session, "kill @e[type=item]");
    run(session, "tp @s 0.5 -60 0.5 0 0");
}

fn dispensing(session: &mut Session) {
    for spot in ["2 -60 3", "0 -60 6"] {
        run(
            session,
            &format!("setblock {spot} minecraft:dispenser[facing=east]"),
        );
        run(
            session,
            &format!(
                r#"item replace block {spot} container.0 with minecraft:pale_oak_boat[custom_name="Ferry"]"#
            ),
        );
    }
    run(session, "setblock 2 -59 3 minecraft:redstone_block");
    run(session, "setblock 0 -59 6 minecraft:redstone_block");
    session
        .transcript
        .hidden_mover_kinds
        .push(type_id("minecraft:pale_oak_boat"));
    step_ticks(session, 5);
    show_saved(session, "@e[type=pale_oak_boat,limit=1]");
    run(
        session,
        r#"tellraw @s {"nbt":"CustomName","entity":"@e[type=pale_oak_boat,limit=1]"}"#,
    );
    run(session, "kill @e[type=pale_oak_boat]");
    run(session, "kill @e[type=item]");
}

fn bubbling(session: &mut Session) {
    bobbing(
        session,
        "jungle_boat",
        r#"15.5 -60.4 0.5 {Tags:["bubbled"]}"#,
    );
    step_ticks(session, BUBBLE_TICKS);
    show_saved(session, "@e[tag=bubbled,limit=1]");
    run(session, "kill @e[tag=bubbled]");
    run(session, "kill @e[type=item]");
}
