use std::net::SocketAddr;
use std::time::Duration;

use calcite_data::Direction;
use calcite_protocol::play;

use super::combat::command;
use super::digging::ONLOOKER;
use super::interaction::{MAIN_HAND, Sequence};
use super::party::{Party, compare_parties};
use super::players::OPERATOR;

pub const GROUP: &str = "brushing";
pub const SETUP: &[&str] = &["gamerule random_tick_speed 0", "setworldspawn 0 -60 0"];

const SAND: [i32; 3] = [0, -61, 0];
const GRAVEL: [i32; 3] = [-2, -59, 0];
const TOP: [f32; 3] = [0.5, 1.0, 0.5];
const EAST_SIDE: [f32; 3] = [1.0, 0.5, 0.5];
const BRUSHING: Duration = Duration::from_millis(2000);
const FALLING: Duration = Duration::from_millis(1500);
const SET_UP: [&str; 6] = [
    "setblock 0 -61 0 suspicious_sand{LootTable:\"minecraft:archaeology/desert_pyramid\",LootTableSeed:7L}",
    "setblock -2 -60 0 stone",
    "setblock -2 -59 0 suspicious_gravel{LootTable:\"minecraft:archaeology/trail_ruins_rare\",LootTableSeed:11L}",
    "data get block -2 -59 0",
    "item replace entity @s hotbar.0 with brush",
    "tp @s 0.5 -60 0.5 0 90",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), GROUP, dust)
}

fn dust(party: &mut Party<'_>) {
    let operator = Sequence::default();
    party.join(OPERATOR);
    party.confirm_teleports(OPERATOR);
    for line in SET_UP {
        command(party, OPERATOR, &[line]);
    }
    party.join(ONLOOKER);
    party.step_for(
        OPERATOR,
        "brushes the sand from above",
        &[operator.click(MAIN_HAND, SAND, Direction::Up, TOP)],
        BRUSHING,
    );
    command(party, OPERATOR, &["tp @s 0.5 -60 0.5 90 0"]);
    party.step_for(
        OPERATOR,
        "brushes the gravel from its side",
        &[operator.click(MAIN_HAND, GRAVEL, Direction::East, EAST_SIDE)],
        BRUSHING,
    );
    command(
        party,
        OPERATOR,
        &[
            "data get entity @s SelectedItem",
            "data get entity @s Inventory",
        ],
    );
    party.step_for(
        OPERATOR,
        "drops suspicious sand",
        &[play::chat_command("setblock 2 -57 2 suspicious_sand")],
        FALLING,
    );
    command(
        party,
        OPERATOR,
        &["data get block 0 -61 0", "data get block -2 -59 0"],
    );
    pick_with_data(party);
    party.leave(ONLOOKER);
    party.leave(OPERATOR);
}

const STOCKED: &[&str] = &[
    "gamemode creative",
    r#"setblock 1 -60 2 chest{CustomName:"Hoard",Items:[{Slot:3b,id:"minecraft:stone",count:5}]}"#,
    r#"setblock 2 -60 2 furnace{cooking_time_spent:40,lit_time_remaining:10,Items:[{Slot:0b,id:"minecraft:raw_iron",count:2}]}"#,
    "setblock 3 -60 2 stone",
];
const PICKED: &[[i32; 3]] = &[[1, -60, 2], [2, -60, 2], [3, -60, 2]];

fn pick_with_data(party: &mut Party<'_>) {
    for line in STOCKED {
        command(party, OPERATOR, &[line]);
    }
    for (slot, pos) in PICKED.iter().enumerate() {
        command(
            party,
            OPERATOR,
            &[&format!("item replace entity @s hotbar.{slot} with air")],
        );
        party.step(
            OPERATOR,
            "picks a block with its data",
            &[play::pick_item_from_block(*pos, true)],
        );
        command(party, OPERATOR, &["data get entity @s SelectedItem"]);
    }
    party.step(
        OPERATOR,
        "picks the chest without its data",
        &[play::pick_item_from_block(PICKED[0], false)],
    );
    command(party, OPERATOR, &["data get entity @s SelectedItem"]);
}
