use std::net::SocketAddr;

use calcite_data::Direction;

use super::commands::run;
use super::interaction::{MAIN_HAND, Sequence, select};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;
use super::sight::short_view;
use super::waits::STEP;

pub const GROUP: &str = "reloaded-block-entities";
const MIDDLE: [f32; 3] = [0.5, 0.5, 0.5];
const SHULKER_BOX: [i32; 3] = [95, -60, 96];
const SETUP: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamemode survival",
    "tp @s 96.5 -60 93.5 0 30",
    r#"setblock 96 -60 96 chest{CustomName:"Box",components:{"minecraft:lore":["Old"],"minecraft:rarity":"epic","minecraft:custom_name":"Shadowed"},Items:[{Slot:0b,id:"minecraft:stone",count:2}]}"#,
    "setblock 97 -60 96 enchanting_table",
    r#"data merge block 97 -60 96 {components:{"minecraft:lore":["Merged"],"minecraft:unknown":1b}}"#,
    r#"data merge block 97 -60 96 {components:{"minecraft:lore":["Merged"],"minecraft:max_damage":0}}"#,
    r#"setblock 98 -60 96 oak_sign{components:{"minecraft:custom_data":{a:1b}},front_text:{messages:["Saved","","",""]}}"#,
    r#"setblock 99 -60 96 furnace{lock:{items:"minecraft:stick",count:{min:1}}}"#,
    r#"setblock 100 -60 96 barrel{lock:{}}"#,
    r#"item replace entity @s hotbar.0 with red_shulker_box[custom_name="Named",lore=["Placed"],!minecraft:max_stack_size,lock={items:"minecraft:stick"},container=[{slot:1,item:{id:"minecraft:apple",count:3}}]]"#,
    r#"item replace entity @s hotbar.1 with oak_sign[custom_name="Sign",lore=["Signed"],rarity="rare"]"#,
    "item replace entity @s hotbar.2 with stick",
    r#"item replace entity @s hotbar.3 with enchanting_table[block_entity_data={id:"minecraft:enchanting_table",CustomName:"Data"},lore=["Table"]]"#,
    r#"item replace entity @s hotbar.4 with oak_sign[block_entity_data={id:"minecraft:sign",is_waxed:1b}]"#,
];
const INSPECT: &[&str] = &[
    "data get block 96 -60 96",
    "data get block 97 -60 96",
    "data get block 98 -60 96",
    "data get block 95 -60 96",
    "data get block 94 -60 96",
    "data get block 99 -60 96",
    "data get block 100 -60 96",
    "data get block 93 -60 96",
    "data get block 92 -60 96",
];
const AWAY: &[&str] = &[
    "advancement grant @s only minecraft:nether/explore_nether minecraft:nether_wastes",
    "gamemode spectator",
    "execute in minecraft:the_nether run tp @s 12.5 34 4.5",
    "execute in minecraft:overworld if loaded 96 -60 96",
];
const BACK: &[&str] = &[
    "execute in minecraft:overworld run tp @s 96.5 -60 93.5 0 30",
    "gamemode survival",
];
const BREAK: &[&str] = &[
    "clone 92 -60 96 100 -60 96 92 -60 98",
    "data get block 95 -60 98",
    "setblock 96 -60 98 air destroy",
    "setblock 95 -60 98 air destroy",
    "setblock 94 -60 98 air destroy",
    "setblock 93 -60 98 air destroy",
    "kill @e[type=item]",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios((vanilla, None), (ours, None), GROUP, &[(OPERATOR, reload)])
}

fn reload(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    session.transcript.scattered_drops = true;
    session.step("shortens view", &[short_view()], STEP);
    run(session, SETUP);
    let operator = Sequence::default();
    session.step(
        "places the locked shulker box",
        &[operator.place_on_top([95, -61, 96])],
        STEP,
    );
    session.step("takes the sign", &[select(1)], STEP);
    session.step(
        "places the named sign",
        &[operator.place_on_top([94, -61, 96])],
        STEP,
    );
    session.step("takes the table", &[select(3)], STEP);
    session.step(
        "places the table with block entity data",
        &[operator.place_on_top([93, -61, 96])],
        STEP,
    );
    session.step("takes the waxed sign", &[select(4)], STEP);
    session.step(
        "places the sign whose data needs an operator",
        &[operator.place_on_top([92, -61, 96])],
        STEP,
    );
    run(session, INSPECT);
    run(session, BREAK);
    run(session, AWAY);
    run(session, BACK);
    run(session, INSPECT);
    let open = |operator: &Sequence, pos| operator.click(MAIN_HAND, pos, Direction::North, MIDDLE);
    session.step("empties the hand", &[select(8)], STEP);
    session.step(
        "finds the shulker box locked",
        &[open(&operator, SHULKER_BOX)],
        STEP,
    );
    session.step(
        "finds the furnace locked",
        &[open(&operator, [99, -60, 96])],
        STEP,
    );
    session.step(
        "opens the barrel with an empty lock",
        &[open(&operator, [100, -60, 96])],
        STEP,
    );
    session.step("takes the stick", &[select(2)], STEP);
    session.step(
        "unlocks the shulker box",
        &[open(&operator, SHULKER_BOX)],
        STEP,
    );
    session.step(
        "unlocks the furnace",
        &[open(&operator, [99, -60, 96])],
        STEP,
    );
}
