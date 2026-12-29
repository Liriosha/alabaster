use std::net::SocketAddr;

use calcite_data::Direction;
use calcite_data::packets::play::serverbound;
use calcite_protocol::configuration;
use calcite_protocol::play;

use super::interaction::{MAIN_HAND, Sequence, select};
use super::join::information;
use super::party::{Party, compare_parties};
use super::players::OPERATOR;
use super::sight::moving;

pub const SCRIBE: &str = "Scribe";
pub const SETUP: &[&str] = &["gamerule random_tick_speed 0", "gamerule block_drops false"];
const FRONT: i32 = 1;
const BACK: i32 = 0;
const STANDING: [i32; 3] = [35, -60, -12];
const WALL: [i32; 3] = [34, -59, -13];
const CEILING: [i32; 3] = [37, -59, -12];
const CHAINED: [i32; 3] = [37, -60, -12];
const WALL_HANGING: [i32; 3] = [36, -59, -13];
const OP_SIGN: [i32; 3] = [33, -60, -12];
const PLAIN_CLICK_SIGN: [i32; 3] = [32, -60, -12];
const LIVE_SIGN: [i32; 3] = [31, -60, -12];
const MIDDLE: [f32; 3] = [0.5, 0.5, 0.5];
const OPERATOR_ITEMS: &[&str] = &[
    "tp @s 35.5 -60 -9.5 160 35",
    "fill 30 -60 -14 38 -58 -14 stone",
    "setblock 37 -58 -12 stone",
    "gamemode survival @s",
    "clear @s",
    "item replace entity @s hotbar.0 with oak_sign 16",
    "item replace entity @s hotbar.1 with oak_hanging_sign 16",
    "item replace entity @s hotbar.2 with red_dye 4",
    "item replace entity @s hotbar.3 with glow_ink_sac 2",
    "item replace entity @s hotbar.4 with ink_sac 2",
    "item replace entity @s hotbar.5 with honeycomb 4",
];
const GROUND: f64 = -60.0;
const OP_SIGNS: &[&str] = &[
    r#"setblock 33 -60 -12 oak_sign[rotation=8]{is_waxed:1b,allow_op_features:1b,front_text:{messages:[{text:"Run",click_event:{action:"run_command",command:"/say clicked"}},{selector:"@p"},{score:{name:"*",objective:"none"}},""]},back_text:{messages:[{text:"Back",click_event:{action:"run_command",command:"say from the back"}},"","",""]}}"#,
    r#"setblock 32 -60 -12 oak_sign[rotation=0]{is_waxed:1b,front_text:{messages:[{text:"No",click_event:{action:"run_command",command:"say never"}},"","",""]}}"#,
    r#"setblock 31 -60 -12 birch_sign[rotation=0]{allow_op_features:1b,front_text:{messages:[{text:"Live",color:"gold",click_event:{action:"run_command",command:"say live"}},"Second","",""]}}"#,
    "data get block 33 -60 -12",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), "signs", sign)
}

fn command(party: &mut Party, actor: &str, command: &str) {
    party.step(
        actor,
        &format!("/{command}"),
        &[play::chat_command(command)],
    );
}

fn commands(party: &mut Party, actor: &str, list: &[&str]) {
    for line in list {
        command(party, actor, line);
    }
}

fn edit(party: &mut Party, actor: &str, label: &str, pos: [i32; 3], lines: &[&str; 4], slot: i32) {
    party.step(actor, label, &[play::sign_update(pos, lines, slot)]);
}

fn walk(party: &mut Party, path: &[[f64; 2]]) {
    for &[x, z] in path {
        party.step(
            SCRIBE,
            &format!("walks to {x} {z}"),
            &moving(Some([x, GROUND, z]), None, true),
        );
    }
}

fn filtering() -> Vec<u8> {
    let mut changed = information();
    changed.text_filtering = true;
    let mut packet = configuration::client_information(&changed).expect("short");
    packet[0] = serverbound::CLIENT_INFORMATION as u8;
    packet
}

fn sign(party: &mut Party) {
    party.join(OPERATOR);
    party.session(OPERATOR).transcript.confirm_teleports = true;
    commands(party, OPERATOR, OPERATOR_ITEMS);
    party.join(SCRIBE);
    party.session(SCRIBE).transcript.confirm_teleports = true;
    let writer = Sequence::default();
    let scribe = Sequence::default();
    place(party, &writer);
    edit_by_hand(party, &writer, &scribe);
    apply(party, &writer);
    lose_editor(party, &writer, &scribe);
    click_commands(party, &writer, &scribe);
    commands(
        party,
        OPERATOR,
        &[
            "data get block 35 -60 -12",
            "data get block 34 -59 -13",
            "data get block 37 -60 -12",
        ],
    );
    party.leave(SCRIBE);
    party.leave(OPERATOR);
}

fn place(party: &mut Party, writer: &Sequence) {
    party.step(
        OPERATOR,
        "places a standing sign",
        &[writer.place_on_top([35, -61, -12])],
    );
    edit(
        party,
        OPERATOR,
        "writes the front",
        STANDING,
        &["Hello", "\u{a7}cRed \u{a7}lbold", "", "\u{a7}zkept"],
        FRONT,
    );
    edit(
        party,
        OPERATOR,
        "writes again without an editor",
        STANDING,
        &["Again", "", "", ""],
        FRONT,
    );
    party.step(
        OPERATOR,
        "places a wall sign",
        &[writer.place_beside([34, -59, -14], Direction::South, 0.5)],
    );
    edit(
        party,
        OPERATOR,
        "writes the wall sign",
        WALL,
        &["Wall", "", "", ""],
        FRONT,
    );
    party.step(OPERATOR, "takes hanging signs", &[select(1)]);
    party.step(
        OPERATOR,
        "hangs a sign from the ceiling",
        &[writer.click(MAIN_HAND, [37, -58, -12], Direction::Down, [0.5, 0.0, 0.5])],
    );
    edit(
        party,
        OPERATOR,
        "writes the hanging sign",
        CEILING,
        &["Hang", "", "", ""],
        FRONT,
    );
    party.step(
        OPERATOR,
        "chains a sign below it",
        &[writer.click(MAIN_HAND, CEILING, Direction::Down, [0.5, 0.0, 0.5])],
    );
    edit(
        party,
        OPERATOR,
        "writes the chained sign",
        CHAINED,
        &["Chain", "", "", ""],
        FRONT,
    );
    party.step(
        OPERATOR,
        "hangs a sign on the wall",
        &[writer.place_beside([36, -59, -14], Direction::South, 0.5)],
    );
    edit(
        party,
        OPERATOR,
        "leaves the wall hanging sign blank",
        WALL_HANGING,
        &["", "", "", ""],
        FRONT,
    );
}

fn edit_by_hand(party: &mut Party, writer: &Sequence, scribe: &Sequence) {
    party.step(OPERATOR, "empties the hand", &[select(8)]);
    party.step(
        SCRIBE,
        "opens the standing sign",
        &[scribe.click(MAIN_HAND, STANDING, Direction::South, MIDDLE)],
    );
    party.step(
        OPERATOR,
        "can't open the sign the scribe edits",
        &[writer.click(MAIN_HAND, STANDING, Direction::South, MIDDLE)],
    );
    edit(
        party,
        OPERATOR,
        "can't write the scribe's sign",
        STANDING,
        &["Mine", "", "", ""],
        FRONT,
    );
    edit(
        party,
        SCRIBE,
        "writes the back",
        STANDING,
        &["Back", "side", "", ""],
        BACK,
    );
    edit(
        party,
        SCRIBE,
        "writes the front",
        STANDING,
        &["Scribe", "", "", ""],
        FRONT,
    );
    party.step(SCRIBE, "turns on text filtering", &[filtering()]);
    party.step(
        SCRIBE,
        "opens the standing sign again",
        &[scribe.click(MAIN_HAND, STANDING, Direction::South, MIDDLE)],
    );
    edit(
        party,
        SCRIBE,
        "writes it filtered",
        STANDING,
        &["Filtered", "\u{a7}4lines", "", ""],
        FRONT,
    );
}

fn apply(party: &mut Party, writer: &Sequence) {
    let click = |writer: &Sequence, pos| writer.click(MAIN_HAND, pos, Direction::South, MIDDLE);
    party.step(OPERATOR, "takes red dye", &[select(2)]);
    party.step(
        OPERATOR,
        "dyes the standing sign",
        &[click(writer, STANDING)],
    );
    party.step(OPERATOR, "dyes it red again", &[click(writer, STANDING)]);
    edit(
        party,
        OPERATOR,
        "closes the editor",
        STANDING,
        &["Dyed", "", "", ""],
        FRONT,
    );
    party.step(
        OPERATOR,
        "dyes the blank wall hanging sign",
        &[click(writer, WALL_HANGING)],
    );
    edit(
        party,
        OPERATOR,
        "closes that editor",
        WALL_HANGING,
        &["", "", "", ""],
        FRONT,
    );
    party.step(OPERATOR, "takes glow ink", &[select(3)]);
    party.step(OPERATOR, "makes the text glow", &[click(writer, STANDING)]);
    party.step(OPERATOR, "takes an ink sac", &[select(4)]);
    party.step(OPERATOR, "puts the glow out", &[click(writer, STANDING)]);
    party.step(OPERATOR, "puts it out again", &[click(writer, STANDING)]);
    edit(
        party,
        OPERATOR,
        "closes the editor again",
        STANDING,
        &["Inked", "", "", ""],
        FRONT,
    );
    party.step(OPERATOR, "takes honeycomb", &[select(5)]);
    party.step(
        OPERATOR,
        "waxes the standing sign",
        &[click(writer, STANDING)],
    );
    party.step(OPERATOR, "can't wax it twice", &[click(writer, STANDING)]);
    party.step(
        OPERATOR,
        "waxes the hanging sign",
        &[click(writer, CEILING)],
    );
    party.step(OPERATOR, "takes dye again", &[select(2)]);
    party.step(OPERATOR, "can't dye wax", &[click(writer, STANDING)]);
    party.step(OPERATOR, "empties the hand again", &[select(8)]);
    party.step(
        OPERATOR,
        "taps the waxed hanging sign",
        &[click(writer, CEILING)],
    );
    edit(
        party,
        OPERATOR,
        "can't write wax",
        STANDING,
        &["Wax", "", "", ""],
        FRONT,
    );
}

fn lose_editor(party: &mut Party, writer: &Sequence, scribe: &Sequence) {
    party.step(
        SCRIBE,
        "opens the wall sign",
        &[scribe.click(MAIN_HAND, WALL, Direction::South, MIDDLE)],
    );
    walk(party, &[[33.5, -6.5], [33.5, -3.5], [33.5, -0.5]]);
    walk(party, &[[33.5, -3.5], [33.5, -6.5], [33.5, -9.5]]);
    party.step(
        OPERATOR,
        "opens the wall sign the scribe left",
        &[writer.click(MAIN_HAND, WALL, Direction::South, MIDDLE)],
    );
    edit(
        party,
        SCRIBE,
        "can't write after leaving",
        WALL,
        &["Late", "", "", ""],
        FRONT,
    );
    edit(
        party,
        OPERATOR,
        "writes the wall sign again",
        WALL,
        &["Kept", "", "", ""],
        FRONT,
    );
}

fn click_commands(party: &mut Party, writer: &Sequence, scribe: &Sequence) {
    commands(party, OPERATOR, OP_SIGNS);
    let click = |hand: &Sequence, pos| hand.click(MAIN_HAND, pos, Direction::South, MIDDLE);
    party.step(
        OPERATOR,
        "clicks the command sign",
        &[click(writer, OP_SIGN)],
    );
    party.step(
        SCRIBE,
        "clicks the command sign too",
        &[click(scribe, OP_SIGN)],
    );
    party.step(
        OPERATOR,
        "clicks the sign without op features",
        &[click(writer, PLAIN_CLICK_SIGN)],
    );
    party.step(
        OPERATOR,
        "clicks the unwaxed command sign",
        &[click(writer, LIVE_SIGN)],
    );
    party.step(OPERATOR, "takes dye for the command sign", &[select(2)]);
    party.step(
        OPERATOR,
        "dyes the unwaxed command sign",
        &[click(writer, LIVE_SIGN)],
    );
    commands(party, OPERATOR, &["data get block 31 -60 -12"]);
}
