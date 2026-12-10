use std::net::SocketAddr;

use calcite_protocol::play::{self, CommandBlockEdit};

use super::commands::{run, step_ticks_at_once};
use super::join::Session;
use super::placement::SETUP;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;
use super::spawned::last_spawned;
use super::waits::STEP;

const BLOCK: [i32; 3] = [0, -60, 2];
const CHAIN_BLOCK: [i32; 3] = [1, -60, 2];
const SEQUENCE: i32 = 0;
const AUTO: i32 = 1;
const REDSTONE: i32 = 2;
const PLACE: &[&str] = &[
    "tick freeze",
    r#"setblock 0 -60 2 command_block[facing=east]{Command:"say before",LastOutput:'"old"'}"#,
    "setblock 1 -60 2 chain_command_block[facing=east]",
];
const CHECK: &[&str] = &[
    "data get block 0 -60 2 Command",
    "data get block 0 -60 2 SuccessCount",
    "data get block 0 -60 2 TrackOutput",
    "data get block 0 -60 2 auto",
    "data get block 0 -60 2 conditionMet",
    "execute if data block 0 -60 2 LastOutput",
    "execute if block 0 -60 2 repeating_command_block[facing=east,conditional=true]",
    "data get block 1 -60 2 Command",
    "data get block 1 -60 2 auto",
    "execute if block 1 -60 2 command_block",
];
const CART: &str =
    r#"summon command_block_minecart 2.5 -60 4.5 {Command:"say cart",UUID:[I;7,7,7,7]}"#;
const CART_CHECK: &[&str] = &[
    r#"tellraw @s {"nbt":"Command","entity":"@e[type=command_block_minecart,limit=1]"}"#,
    r#"tellraw @s {"nbt":"TrackOutput","entity":"@e[type=command_block_minecart,limit=1]"}"#,
];
const CLEAN: &[&str] = &[
    "fill 0 -60 2 1 -60 2 air",
    "kill @e[type=command_block_minecart]",
    "kill @e[type=item]",
    "tick unfreeze",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "command-editing",
        &[(OPERATOR, edit)],
    )
}

fn edit_block(session: &mut Session, label: &str, edit: CommandBlockEdit) {
    session.step(label, &[play::set_command_block(&edit)], STEP);
}

fn edit_at(pos: [i32; 3], command: &str, mode: i32, flags: [bool; 3]) -> CommandBlockEdit {
    let [track_output, conditional, automatic] = flags;
    CommandBlockEdit {
        pos,
        command: command.to_owned(),
        mode,
        track_output,
        conditional,
        automatic,
    }
}

fn edit(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    run(session, SETUP);
    run(session, PLACE);
    edit_block(
        session,
        "sets a command",
        edit_at(BLOCK, "say edited", REDSTONE, [true, false, false]),
    );
    run(session, CHECK);
    edit_block(
        session,
        "turns it repeating",
        edit_at(BLOCK, "say again", AUTO, [true, true, true]),
    );
    run(session, CHECK);
    edit_block(
        session,
        "clears the output",
        edit_at(BLOCK, "", AUTO, [false, false, true]),
    );
    edit_block(
        session,
        "makes the chain automatic",
        edit_at(CHAIN_BLOCK, "say chained", SEQUENCE, [true, false, true]),
    );
    run(session, CHECK);
    edit_block(
        session,
        "turns the chain into an impulse block",
        edit_at(CHAIN_BLOCK, "say impulse", REDSTONE, [true, false, false]),
    );
    run(session, CHECK);
    run(session, &["gamerule command_blocks_work false"]);
    edit_block(
        session,
        "edits while disabled",
        edit_at(BLOCK, "say disabled", AUTO, [true, false, true]),
    );
    run(session, &["gamerule command_blocks_work true"]);
    run(session, CHECK);
    edit_block(
        session,
        "edits air",
        edit_at([3, -60, 2], "say nothing", REDSTONE, [true, false, false]),
    );
    run(session, &["gamemode survival"]);
    edit_block(
        session,
        "edits in survival",
        edit_at(BLOCK, "say refused", REDSTONE, [true, false, false]),
    );
    run(session, &["gamemode creative"]);
    step_ticks_at_once(session, 2);
    run(session, CHECK);
    run(session, &["data merge block 0 -60 2 {auto:0b}"]);
    step_ticks_at_once(session, 1);
    run(session, &[CART]);
    let cart = last_spawned(session, "minecraft:command_block_minecart");
    session.step(
        "edits the cart",
        &[play::set_command_minecart(cart, "say edited cart", false)],
        STEP,
    );
    run(session, CART_CHECK);
    session.step(
        "clears the cart",
        &[play::set_command_minecart(cart, "", true)],
        STEP,
    );
    run(session, CART_CHECK);
    run(session, CLEAN);
}
