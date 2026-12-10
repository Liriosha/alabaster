use std::path::Path;

use calcite_data::Direction;
use calcite_protocol::play::{
    self,
    ClickInput::{Pickup, QuickMove},
};

use super::clicks::{Click, click, clicks, container_clicks};
use super::commands::{run, suggest};
use super::datapacks::{add_later, remove_file, run_reloading};
use super::interaction::{MAIN_HAND, Sequence};
use super::join::Session;
use super::pair::Pair;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;
use super::waits::STEP;

const GROUP: &str = "custom-recipes";
const LOADING: std::time::Duration = std::time::Duration::from_secs(1);
const BROKEN: &str = "broken";
const BROKEN_FILES: [&str; 6] = [
    "broken/data/broken/recipe/syntax.json",
    "broken/data/broken/recipe/unknown.json",
    "broken/data/broken/recipe/pattern.json",
    "broken/data/broken/recipe/serializer.json",
    "broken/data/broken/recipe/fields.json",
    "broken/data/broken/recipe/spaces.json",
];

const SETUP: &[&str] = &[
    "clear",
    "recipe take @s *",
    "item replace entity @s inventory.0 with dirt 4",
    "item replace entity @s inventory.1 with gravel 2",
    "item replace entity @s inventory.2 with oak_log 4",
    "item replace entity @s inventory.3 with white_wool 2",
    "item replace entity @s inventory.4 with gold_ingot 3",
];

const BOOK_COMMANDS: &[&str] = &[
    "recipe give @s custom:dirt_diamond",
    "recipe give @s custom:wand",
    "recipe give @s minecraft:stick",
    "recipe give @s custom:impossible",
    "recipe give @s custom:tinted",
    "recipe give @s custom:cut",
    "recipe give @s custom:emerald",
    "recipe take @s custom:wand",
    "recipe give @s custom:missing",
    "recipe give @s minecraft:crafting_special_repairitem",
];

const FAR_CHUNK: &[&str] = &["forceload add 404 404"];

const BREWING: &[&str] = &[
    "tp @s 0.5 -60 0.5 -90 0",
    "tick freeze",
    r#"setblock 402 -60 404 brewing_stand{Fuel:5,Items:[{Slot:0b,id:"minecraft:potion",count:1,components:{"minecraft:potion_contents":{potion:"minecraft:strong_strength"}}},{Slot:3b,id:"minecraft:stick",count:1}]}"#,
    r#"setblock 404 -60 404 brewing_stand{Fuel:5,Items:[{Slot:0b,id:"minecraft:potion",count:1,components:{"minecraft:potion_contents":{potion:"minecraft:strength"}}},{Slot:3b,id:"minecraft:stick",count:1}]}"#,
    r#"setblock 406 -60 404 brewing_stand{Fuel:5,Items:[{Slot:0b,id:"minecraft:potion",count:1,components:{"minecraft:potion_contents":{potion:"minecraft:water",custom_effects:[{id:"minecraft:strength",amplifier:2b,duration:200}]}}},{Slot:3b,id:"minecraft:stick",count:1}]}"#,
    "tick step 2",
    "data get block 402 -60 404 BrewTime",
    "data get block 404 -60 404 BrewTime",
    "data get block 406 -60 404 BrewTime",
    "data remove block 402 -60 404 Items",
    "data remove block 404 -60 404 Items",
    "data remove block 406 -60 404 Items",
    "fill 402 -60 404 406 -60 404 air",
    "forceload remove 404 404",
    "tick unfreeze",
];

const SMITHY: &[&str] = &[
    "gamerule random_tick_speed 0",
    "setblock 2 -60 -2 smithing_table",
    "recipe give @s custom:stripes",
    "item replace entity @s inventory.20 with paper",
    "item replace entity @s inventory.21 with iron_chestplate",
    "item replace entity @s inventory.22 with gold_ingot 2",
];

const SMITHING_TABLE: [i32; 3] = [2, -60, -2];
const SIDE: [f32; 3] = [0.0, 0.5, 0.5];

const SMITHING: &[Click] = &[
    click("shifts the paper in", 24, 0, QuickMove, &[], ""),
    click("shifts the chestplate in", 25, 0, QuickMove, &[], ""),
    click("shifts gold in", 26, 0, QuickMove, &[], ""),
    click(
        "shifts the striped chestplate out",
        3,
        0,
        QuickMove,
        &[],
        "",
    ),
];

const SUGGESTIONS: &[&str] = &["/recipe give @s custom:", "/recipe take @s minecraft:sti"];

const BROKEN_COMMANDS: &[&str] = &[
    "reload",
    "recipe give @s custom:wand",
    "datapack list enabled",
];

const FIXED_COMMANDS: &[&str] = &[
    "reload",
    "recipe give @s custom:wand",
    "datapack disable \"file/custom\"",
    "recipe give @s minecraft:stick",
    "recipe give @s custom:dirt_diamond",
    "datapack enable \"file/custom\"",
    "recipe take @s custom:dirt_diamond",
];

const CUTTER: &[&str] = &[
    "tp @s 0.5 -60 0.5 -90 0",
    "setblock 2 -60 2 stonecutter",
    "clear",
    "recipe take @s custom:cut",
    "item replace entity @s inventory.5 with dirt 3",
];
const STONECUTTER: [i32; 3] = [2, -60, 2];
const DROPPED: &[&str] = &["datapack disable \"file/custom\""];
const RESTORED: &[&str] = &[
    "datapack enable \"file/custom\"",
    "recipe give @s custom:cut",
    "data get entity @s Inventory",
    "setblock 2 -60 2 air",
];

pub fn compare(pair: &mut Pair) -> Vec<String> {
    let (vanilla, ours) = pair.addresses();
    let dirs = [pair.vanilla.dir.clone(), pair.ours.dir.clone()];
    let servers: [&Path; 2] = [dirs[0].as_path(), dirs[1].as_path()];
    let mut failures = compare_scenarios(
        (vanilla, None),
        (ours, None),
        "custom recipes",
        &[(OPERATOR, started)],
    );
    add_later(GROUP, BROKEN, servers);
    failures.extend(compare_scenarios(
        (vanilla, None),
        (ours, None),
        "broken recipes",
        &[(OPERATOR, broken)],
    ));
    for file in BROKEN_FILES {
        remove_file(servers, file);
    }
    failures.extend(compare_scenarios(
        (vanilla, None),
        (ours, None),
        "fixed recipes",
        &[(OPERATOR, fixed)],
    ));
    failures
}

fn craft(session: &mut Session) {
    let steps = [
        click("pick up dirt", 9, 0, Pickup, &[], ""),
        click("dirt into grid", 1, 1, Pickup, &[], ""),
        click("more dirt into grid", 2, 1, Pickup, &[], ""),
        click("dirt back", 9, 0, Pickup, &[], ""),
        click("take diamonds", 0, 0, QuickMove, &[], ""),
        click("pick up gravel", 10, 0, Pickup, &[], ""),
        click("gravel into grid", 3, 1, Pickup, &[], ""),
        click("gravel back", 10, 0, Pickup, &[], ""),
        click("take sticks", 0, 0, QuickMove, &[], ""),
        click("pick up logs", 11, 0, Pickup, &[], ""),
        click("log top left", 1, 1, Pickup, &[], ""),
        click("log bottom right", 4, 1, Pickup, &[], ""),
        click("logs back", 11, 0, Pickup, &[], ""),
        click("take wand", 0, 0, Pickup, &[], ""),
        click("wand away", 20, 0, Pickup, &[], ""),
        click("pick up wool", 12, 0, Pickup, &[], ""),
        click("wool into grid", 1, 1, Pickup, &[], ""),
        click("wool back", 12, 0, Pickup, &[], ""),
        click("pick up gold", 13, 0, Pickup, &[], ""),
        click("gold into grid", 2, 1, Pickup, &[], ""),
        click("more gold into grid", 3, 1, Pickup, &[], ""),
        click("gold back", 13, 0, Pickup, &[], ""),
        click("take gilded wool", 0, 0, QuickMove, &[], ""),
    ];
    for step in steps {
        clicks(session, &[step]);
    }
}

fn smithy(session: &mut Session) {
    run(session, SMITHY);
    let hand = Sequence::default();
    session.step(
        "opens the smithing table",
        &[hand.click(MAIN_HAND, SMITHING_TABLE, Direction::Up, SIDE)],
        STEP,
    );
    container_clicks(session, SMITHING);
    let container = session.transcript.container;
    session.step(
        "closes the smithing table",
        &[play::container_close(container)],
        STEP,
    );
    run(session, &["data get entity @s Inventory[{Slot:9b}]"]);
}

fn started(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    run(session, SETUP);
    run_reloading(session, BOOK_COMMANDS);
    suggest(session, SUGGESTIONS);
    craft(session);
    run(session, FAR_CHUNK);
    session.step("waits for the far chunk to load", &[], LOADING);
    run(session, BREWING);
    smithy(session);
    run_reloading(session, &["reload"]);
}

fn broken(session: &mut Session) {
    run_reloading(session, BROKEN_COMMANDS);
}

fn fixed(session: &mut Session) {
    run_reloading(session, FIXED_COMMANDS);
    session.transcript.confirm_teleports = true;
    run(session, CUTTER);
    let hand = Sequence::default();
    session.step(
        "opens the stonecutter",
        &[hand.click(MAIN_HAND, STONECUTTER, Direction::Up, SIDE)],
        STEP,
    );
    container_clicks(
        session,
        &[click("shifts dirt in", 7, 0, QuickMove, &[], "")],
    );
    let container = session.transcript.container;
    session.step(
        "picks the pack's cut",
        &[play::container_button_click(container, 0)],
        STEP,
    );
    run_reloading(session, DROPPED);
    container_clicks(
        session,
        &[
            click(
                "takes a cut whose recipe the reload dropped",
                1,
                0,
                Pickup,
                &[],
                "",
            ),
            click("puts it away", 20, 0, Pickup, &[], ""),
        ],
    );
    container_clicks(
        session,
        &[click("shifts the next cut out", 1, 0, QuickMove, &[], "")],
    );
    session.step(
        "closes the stonecutter",
        &[play::container_close(container)],
        STEP,
    );
    run_reloading(session, RESTORED);
}
