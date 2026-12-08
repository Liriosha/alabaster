use std::net::SocketAddr;

use calcite_protocol::play;

use super::block_entities;
use super::commands::{run, suggest};
use super::join::Session;
use super::players::OPERATOR;
use super::redstone;
use super::scenario::compare_scenarios;
use super::waits::STEP;

pub const WATCHER: &str = "Watcher";

const SETBLOCK_COMMANDS: &[&str] = &[
    "setblock 3 -60 3 stone",
    "setblock 3 -60 3 stone",
    "setblock 3 -60 3 stone keep",
    "setblock 3 -59 3 stone keep",
    "setblock 3 -59 3 air replace",
    "setblock 4 -60 4 bedrock",
    "setblock 4 -60 4 barrier destroy",
    "setblock 4 -60 4 air destroy",
    "setblock 4 -60 4 air destroy",
    "setblock 4 -60 4 bedrock strict",
    "setblock 5 -60 5 oak_fence strict",
    "setblock 6 -60 5 oak_fence",
    "setblock 7 -60 5 cobblestone_wall",
    "setblock 6 -60 6 oak_fence_gate[facing=east]",
    "setblock 6 -60 4 oak_fence_gate[facing=north]",
    "setblock 6 -60 3 nether_brick_fence",
    "setblock 6 -60 7 stone",
    "setblock 8 -60 5 iron_bars",
    "setblock 9 -60 5 glass_pane",
    "setblock 9 -60 6 stone",
    "setblock 10 -60 5 red_stained_glass_pane",
    "setblock 3 -60 8 oak_stairs[facing=east]",
    "setblock 4 -60 8 oak_stairs[facing=north]",
    "setblock 3 -60 9 oak_stairs[facing=east,half=top]",
    "setblock 3 -60 7 oak_stairs[facing=south]",
    "setblock 4 -60 9 stone_stairs[facing=west]",
    "setblock 12 -60 3 snow_block",
    "setblock 12 -60 3 air",
    "setblock 12 -60 4 snow_block strict",
    "setblock 12 -60 5 oak_fence[north=true,south=true]",
    "setblock 12 -60 6 oak_fence[north=true] strict",
    "setblock 3 -60 3 stone{a:1b}",
    "setblock 3 -60 3 Stone",
    "setblock 3 -60 3 nope",
    "setblock 3 -60 3 minecraft:",
    "setblock 3 -60 3 #minecraft:logs",
    "setblock 3 -60 3 oak_stairs[",
    "setblock 3 -60 3 oak_stairs[facing",
    "setblock 3 -60 3 oak_stairs[facing]",
    "setblock 3 -60 3 oak_stairs[facing=",
    "setblock 3 -60 3 oak_stairs[facing=up]",
    "setblock 3 -60 3 oak_stairs[nope=1]",
    "setblock 3 -60 3 oak_stairs[facing=east,facing=west]",
    "setblock 3 -60 3 oak_stairs[facing=east half=top]",
    "setblock 3 -60 3 oak_stairs[facing=east,",
    "setblock 13 -60 8 oak_stairs[ facing = west , half = top ]",
    "setblock 13 -60 9 oak_stairs[facing=\"south\"]",
    "setblock 13 -60 10 snow[layers=03]",
    "setblock 13 -60 11 snow[layers=+2]",
    "setblock 13 -60 13 snow[layers=\"\u{0663}\"]",
    "setblock 13 -60 14 snow[layers=\"+\u{ff15}\"]",
    "setblock 3 -60 3 snow[layers=\"\u{0669}\"]",
    "setblock 3 -60 3 snow[layers=9]",
    "setblock 3 -60 3 snow[layers=-0]",
    "setblock 13 -60 12 stone[]",
    "setblock 3 -60 3 stone{",
    "setblock 3 -60 3 stone extra",
    "setblock 3 -60 2000 stone",
    "setblock 3 400 3 stone",
    "setblock 3 -65 3 stone",
    "setblock ~3 ~ ~5 cobblestone",
    "setblock ^ ^ ^4 cobblestone",
];

const WALL_UNDER_BAMBOO: &[&str] = &[
    "gamerule block_drops false",
    "tick freeze",
    "setblock 40 -60 18 cobblestone_wall",
    "setblock 40 -60 20 cobblestone_wall",
    "setblock 40 -59 19 bamboo strict",
    "setblock 40 -60 19 cobblestone_wall",
    "execute if block 40 -60 19 cobblestone_wall[up=true]",
    "setblock 42 -60 18 cobblestone_wall",
    "setblock 42 -60 20 cobblestone_wall",
    "setblock 42 -59 19 bamboo strict",
    "setblock 42 -60 19 cobblestone_wall",
    "execute if block 42 -60 19 cobblestone_wall[up=true]",
    "fill 40 -60 18 42 -59 20 air",
    "tick unfreeze",
    "gamerule block_drops true",
];

const FILL_COMMANDS: &[&str] = &[
    "fill 3 -60 -3 5 -58 -5 stone",
    "fill 3 -60 -3 5 -58 -5 stone",
    "fill 3 -60 -3 5 -58 -5 glass hollow",
    "fill 3 -60 -3 5 -58 -5 bedrock outline",
    "fill 3 -60 -3 5 -58 -5 dirt replace glass",
    "fill 3 -60 -3 5 -58 -5 barrier replace #minecraft:dirt",
    "fill 3 -60 -3 5 -58 -5 bedrock replace air",
    "fill 3 -60 -3 5 -58 -5 light[level=3] destroy",
    "fill 3 -60 -3 5 -58 -5 air keep",
    "fill 3 -60 -3 5 -58 -5 air replace light[level=3]",
    "fill 3 -60 -3 5 -58 -5 stone keep",
    "fill 3 -60 -3 5 -58 -5 oak_fence strict",
    "fill 3 -60 -3 5 -58 -5 oak_fence",
    "fill 3 -60 -3 5 -58 -5 cobblestone_wall replace oak_fence[east=true]",
    "fill 3 -60 -3 5 -58 -5 andesite_wall replace #minecraft:walls[east=low]",
    "fill 3 -60 -3 5 -58 -5 stone replace #minecraft:walls[nope=low]",
    "fill 3 -60 -3 5 -58 -5 stone replace #minecraft:walls[up=yes]",
    "fill 3 -60 -3 5 -58 -5 bricks replace #minecraft:walls[up=true] outline",
    "fill 3 -60 -3 5 -58 -5 glass_pane replace #minecraft:walls hollow",
    "fill 3 -60 -3 5 -58 -5 air replace stone{a:1b}",
    "fill 3 -60 -3 5 -58 -5 bedrock replace bricks strict",
    "fill 3 -60 -3 5 -58 -5 air",
    "fill 14 -60 6 17 -60 7 stone",
    "fill 14 -51 6 15 -47 6 stone",
    "fill 3 -60 12 6 -60 12 glass_pane",
    "fill 3 -60 13 6 -59 13 cobblestone_wall",
    "fill 4 -58 13 5 -58 13 stone",
    "fill 3 -60 14 6 -60 16 oak_stairs[facing=north]",
    "fill 8 -60 8 10 -60 10 cobblestone_wall",
    "setblock 9 -59 9 stone",
    "setblock 9 -59 9 stone_slab",
    "fill 128 -60 3 130 -58 5 stone",
    "fill 128 -60 3 130 -58 5 air",
    "fill -40 -60 -40 40 -50 40 stone",
    "fill 0 -60 0 1000 -60 0 stone",
    "fill 3 400 3 4 400 4 stone",
    "fill 3 -60 3 4 -60 4 #minecraft:logs",
    "fill 3 -60 3 4 -60 4 stone replace #minecraft:nope",
    "fill 3 -60 3 4 -60 4 stone replace #nope:",
    "fill 3 -60 3 4 -60 4 stone replace #minecraft:logs[",
    "fill 3 -60 3 4 -60 4 stone replace #minecraft:logs[axis",
    "fill 3 -60 3 4 -60 4 stone replace #minecraft:logs[axis=",
    "fill 3 -60 3 4 -60 4 stone replace #minecraft:logs[axis=x,axis=y]",
    "fill 3 -60 3 4 -60 4 stone replace #minecraft:logs[axis=x axis=y]",
    "fill 3 -60 3 4 -60 4 stone replace oak_stairs[shape=nope]",
    "fill 3 -60 3 4 -60 4 stone replace",
    "fill 3 -60 3 4 -60 4 stone bogus",
];

const CLONE_COMMANDS: &[&str] = &[
    "fill 20 -60 3 22 -58 5 stone",
    "fill 21 -59 4 21 -58 4 air",
    "setblock 20 -58 3 oak_fence",
    "setblock 22 -58 5 cobblestone_wall",
    "setblock 20 -60 5 oak_stairs[facing=west]",
    "clone 20 -60 3 22 -58 5 24 -60 3",
    "clone 20 -60 3 22 -58 5 24 -60 3",
    "clone 20 -60 3 22 -58 5 21 -60 3",
    "clone 20 -60 3 22 -58 5 21 -60 3 replace force",
    "clone 20 -60 3 22 -58 5 20 -60 3 force",
    "clone 20 -60 3 22 -58 5 30 -60 3 masked",
    "clone 20 -60 3 22 -58 5 30 -60 8 filtered stone move",
    "clone 20 -60 3 22 -58 5 30 -60 12 strict",
    "clone 20 -60 3 22 -58 5 30 -60 12 strict masked normal",
    "clone 30 -60 12 32 -58 14 31 -60 12 strict replace move",
    "clone 20 -60 3 22 -58 5 25 -60 12 filtered #minecraft:walls force",
    "clone 20 -60 3 22 -58 5 34 -60 3 replace normal",
    "clone from minecraft:overworld 20 -60 3 22 -58 5 to minecraft:overworld 40 -60 3",
    "clone from minecraft:overworld 20 -60 3 22 -58 5 40 -60 8 masked move",
    "clone 20 -60 3 22 -58 5 to minecraft:overworld 40 -60 12 strict",
    "clone from minecraft:the_nether 20 -60 3 22 -58 5 40 -60 3",
    "clone 20 -60 3 22 -58 5 to minecraft:the_end 40 -60 3",
    "clone from minecraft:nope 20 -60 3 22 -58 5 40 -60 3",
    "clone 50 -45 50 51 -45 51 52 -45 50 masked",
    "clone 50 -45 50 51 -45 51 52 -45 50",
    "clone -40 -60 -40 40 -50 40 0 -60 60",
    "clone 20 -60 3 22 -58 5 2000 -60 3",
    "clone 20 -60 3 22 -58 2000 40 -60 3",
    "clone 20 -60 3 22 400 5 40 -60 3",
    "clone 20 -60 3 22 -58 5 40 383 3",
    "clone 20 -60 3 22 -58 5 40 -60 3 filtered",
    "clone 20 -60 3 22 -58 5 40 -60 3 filtered #minecraft:logs[axis=x] bogus",
];

const EXECUTE_BLOCK_COMMANDS: &[&str] = &[
    "execute if block 3 -61 3 grass_block",
    "execute if block 3 -61 3 #minecraft:dirt",
    "execute if block 3 -61 3 #minecraft:dirt[snowy=false]",
    "execute unless block 3 -61 3 grass_block[snowy=false]",
    "execute if block 3 -61 3 grass_block{foo:1b}",
    "execute if block 3 -61 3 #minecraft:logs",
    "execute if block 3 -61 2000 stone",
    "execute if block 3 400 3 stone",
    "execute if block 3 -61 3 #nope",
    "execute if block 3 -61 3 #minecraft:dirt[snowy=false,snowy=true]",
    "execute if block 3 -61 3 #minecraft:dirt[snowy]",
    "execute if block 3 -61 3 #minecraft:dirt[snowy=",
    "execute if block 3 -61 3 grass_block run say grass",
    "execute unless block 3 -61 3 grass_block run say not grass",
    "execute if blocks 20 -60 3 22 -58 5 34 -60 3 all",
    "execute if blocks 20 -60 3 22 -58 5 34 -60 3 masked",
    "execute unless blocks 20 -60 3 22 -58 5 34 -60 3 all",
    "execute unless blocks 20 -60 3 22 -58 5 0 -60 3 masked",
    "execute if blocks 20 -60 3 22 -58 5 0 -60 3 all",
    "execute if blocks 50 -45 50 51 -45 51 52 -45 50 masked",
    "execute if blocks -40 -60 -40 40 -50 40 0 -60 60 all",
    "execute if blocks 20 -60 3 22 -58 5 2000 -60 3 all",
    "execute if blocks 20 -60 3 22 -58 5 34 -60 3 all run say same",
    "execute unless blocks 20 -60 3 22 -58 5 0 -60 3 all run say different",
    "execute store result score @s blocks run execute if blocks 20 -60 3 22 -58 5 34 -60 3 all",
    "execute store success storage blocks:test found byte 1 if block 3 -61 3 grass_block",
    "data get storage blocks:test found",
];

const BLOCK_SUGGESTIONS: &[&str] = &[
    "/setblock 3 -60 3 ",
    "/setblock 3 -60 3 oak_st",
    "/setblock 3 -60 3 minecraft:oak_st",
    "/setblock 3 -60 3 oak_stairs",
    "/setblock 3 -60 3 oak_stairs[",
    "/setblock 3 -60 3 oak_stairs[fa",
    "/setblock 3 -60 3 oak_stairs[facing",
    "/setblock 3 -60 3 oak_stairs[facing=",
    "/setblock 3 -60 3 oak_stairs[facing=ea",
    "/setblock 3 -60 3 oak_stairs[facing=east",
    "/setblock 3 -60 3 oak_stairs[facing=east,",
    "/setblock 3 -60 3 oak_stairs[facing=east,h",
    "/setblock 3 -60 3 oak_stairs[facing=east]",
    "/setblock 3 -60 3 note_block[note=",
    "/setblock 3 -60 3 snow[layers=",
    "/setblock 3 -60 3 chest",
    "/setblock 3 -60 3 chest[]",
    "/setblock 3 -60 3 stone",
    "/setblock 3 -60 3 #",
    "/setblock 3 -60 3 stone ",
    "/fill 3 -60 3 4 -60 4 stone replace ",
    "/fill 3 -60 3 4 -60 4 stone replace #",
    "/fill 3 -60 3 4 -60 4 stone replace #minecraft:l",
    "/fill 3 -60 3 4 -60 4 stone replace #minecraft:logs",
    "/fill 3 -60 3 4 -60 4 stone replace #minecraft:logs[",
    "/fill 3 -60 3 4 -60 4 stone replace #minecraft:logs[ax",
    "/fill 3 -60 3 4 -60 4 stone replace #minecraft:logs[axis=",
    "/fill 3 -60 3 4 -60 4 stone replace #minecraft:logs[axis=x",
    "/fill 3 -60 3 4 -60 4 stone replace #minecraft:logs[axis=x,",
    "/fill 3 -60 3 4 -60 4 stone replace #minecraft:dirt",
    "/fill 3 -60 3 4 -60 4 stone replace #minecraft:dirt[snowy=",
    "/fill 3 -60 3 4 -60 4 stone replace #minecraft:beds",
    "/fill 3 -60 3 4 -60 4 stone replace #minecraft:beds[]",
    "/fill 3 -60 3 4 -60 4 stone ",
    "/clone 20 -60 3 22 -58 5 40 -60 3 filtered ",
    "/clone 20 -60 3 22 -58 5 40 -60 3 ",
    "/execute if block 3 -61 3 ",
    "/execute if block 3 -61 3 grass_block[snowy=",
    "/execute if blocks 20 -60 3 22 -58 5 34 -60 3 ",
];

const PALETTE_COMMANDS: &[&str] = &[
    "fill 16 -63 -16 16 -63 -16 stone",
    "fill 17 -63 -16 17 -63 -16 granite",
    "fill 18 -63 -16 18 -63 -16 diorite",
    "fill 19 -63 -16 19 -63 -16 andesite",
    "fill 20 -63 -16 20 -63 -16 cobblestone",
    "fill 21 -63 -16 21 -63 -16 oak_planks",
    "fill 22 -63 -16 22 -63 -16 spruce_planks",
    "fill 23 -63 -16 23 -63 -16 birch_planks",
    "fill 24 -63 -16 24 -63 -16 bricks",
    "fill 25 -63 -16 25 -63 -16 sandstone",
    "fill 26 -63 -16 26 -63 -16 gold_block",
    "fill 27 -63 -16 27 -63 -16 iron_block",
    "fill 28 -63 -15 28 -62 -14 stone",
    "fill 16 -63 -10 31 -62 -1 obsidian",
    "fill 17 -63 -9 30 -62 -2 dirt",
    "fill 16 -63 16 16 -63 16 stone",
    "fill 17 -63 16 17 -63 16 granite",
    "fill 18 -63 16 18 -63 16 diorite",
    "fill 19 -63 16 19 -63 16 andesite",
    "fill 20 -63 16 20 -63 16 cobblestone",
    "fill 21 -63 16 21 -63 16 oak_planks",
    "fill 22 -63 16 22 -63 16 spruce_planks",
    "fill 23 -63 16 23 -63 16 birch_planks",
    "fill 24 -63 16 24 -63 16 bricks",
    "fill 25 -63 16 25 -63 16 sandstone",
    "fill 26 -63 16 26 -63 16 gold_block",
    "fill 27 -63 16 27 -63 16 iron_block",
    "fill 28 -63 16 28 -63 16 diamond_block",
    "fill 29 -63 16 29 -63 16 emerald_block",
    "fill 16 -63 16 29 -63 16 dirt",
    "fill -16 -63 16 -1 -62 31 stone",
    "fill -16 -63 16 -1 -62 31 dirt replace stone",
    "fill -32 -62 -32 -17 -62 -17 stone",
    "fill -32 -62 -32 -17 -62 -17 dirt",
];

const FAR_COMMANDS: &[&str] = &[
    "forceload add 400 0",
    "forceload add 460 0",
    "fill 400 -60 0 460 -60 0 stone",
    "execute if blocks 400 -60 0 460 -60 0 400 -60 0 all",
    "execute if blocks 400 -61 0 460 -61 0 400 -60 0 all",
    "forceload remove 400 0",
    "forceload remove 460 0",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "block commands",
        &[(OPERATOR, commands)],
    )
}

pub fn compare_chunks(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "block chunks",
        &[(OPERATOR, palettes), (WATCHER, watch)],
    )
}

fn commands(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    run(
        session,
        &[
            "gamerule random_tick_speed 0",
            "scoreboard objectives add blocks dummy",
        ],
    );
    run(session, SETBLOCK_COMMANDS);
    run(session, WALL_UNDER_BAMBOO);
    run(session, FILL_COMMANDS);
    run(session, CLONE_COMMANDS);
    run(session, EXECUTE_BLOCK_COMMANDS);
    run(session, FAR_COMMANDS);
    run(session, block_entities::COMMANDS);
    run(session, redstone::LAMPS);
    suggest(session, BLOCK_SUGGESTIONS);
    run(session, redstone::FROZEN);
}

fn palettes(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    run(session, &["gamerule random_tick_speed 0", KEEP_LOADED]);
    run(session, PALETTE_COMMANDS);
    run(session, block_entities::UNDERGROUND);
    let notes = note_blocks();
    for (index, batch) in notes.chunks(NOTES_PER_STEP).enumerate() {
        let packets: Vec<Vec<u8>> = batch
            .iter()
            .map(|command| play::chat_command(command))
            .collect();
        session.burst(&format!("note blocks {index}"), &packets);
    }
}

fn watch(session: &mut Session) {
    session.step("watching", &[], STEP);
}

const NOTES_PER_STEP: usize = 20;
const KEEP_LOADED: &str = "forceload add -32 -32 31 31";
const NOTE_INSTRUMENTS: [&str; 11] = [
    "harp",
    "basedrum",
    "snare",
    "hat",
    "bass",
    "flute",
    "bell",
    "guitar",
    "chime",
    "xylophone",
    "iron_xylophone",
];
const NOTES: i32 = 25;

fn note_blocks() -> Vec<String> {
    let mut commands = Vec::new();
    for (index, instrument) in NOTE_INSTRUMENTS.iter().enumerate() {
        for note in 0..NOTES {
            let slot = index as i32 * NOTES + note;
            let (x, z, y) = (16 + slot % 16, 16 + slot / 16 % 16, -63 + slot / 256);
            commands.push(format!(
                "setblock {x} {y} {z} note_block[instrument={instrument},note={note}] strict"
            ));
        }
    }
    commands
}
