use std::net::SocketAddr;

use calcite_data::Direction;
use calcite_protocol::play::{self, ClickInput};

use super::clicks::{Click, click, container_clicks};
use super::commands::{run, step_ticks};
use super::interaction::{MAIN_HAND, Sequence};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;
use super::waits::STEP;
use ClickInput::{Pickup, QuickMove};

const FURNACE: [i32; 3] = [2, -60, 0];
const BLAST_FURNACE: [i32; 3] = [2, -60, 2];
const SMOKER: [i32; 3] = [2, -60, -2];
const SIDE: [f32; 3] = [0.0, 0.5, 0.5];

const SETUP: &[&str] = &[
    "tp @s 0.5 -60 0.5 -90 0",
    "setblock 2 -60 0 furnace[facing=west]",
    "setblock 2 -60 2 blast_furnace[facing=west]",
    r#"setblock 2 -60 -2 smoker[facing=west]{CustomName:"Smokehouse"}"#,
    "clear",
    "item replace entity @s inventory.0 with raw_gold 4",
    "item replace entity @s inventory.1 with coal 4",
    "item replace entity @s inventory.2 with beef 2",
    "item replace entity @s inventory.3 with bucket 2",
    "item replace entity @s inventory.4 with lava_bucket",
    "item replace entity @s inventory.5 with wet_sponge 2",
    "item replace entity @s inventory.6 with raw_gold 2",
    "item replace entity @s inventory.7 with dirt 5",
    "item replace entity @s inventory.8 with stick 8",
    "tick freeze",
];

const HOPPERS: &[&str] = &[
    "setblock 6 -60 6 furnace[facing=west]",
    r#"setblock 6 -59 6 hopper[facing=down]{Items:[{Slot:0b,id:"minecraft:raw_iron",count:2}]}"#,
    r#"setblock 7 -60 6 hopper[facing=west]{Items:[{Slot:0b,id:"minecraft:raw_iron",count:1},{Slot:1b,id:"minecraft:coal",count:2},{Slot:2b,id:"minecraft:bucket",count:1}]}"#,
    "setblock 5 -60 6 comparator[facing=west]",
    r#"setblock 6 -60 8 furnace[facing=west]{Items:[{Slot:1b,id:"minecraft:water_bucket",count:1}]}"#,
    "setblock 6 -61 8 hopper[facing=down]",
    r#"setblock 6 -60 10 furnace[facing=west]{Items:[{Slot:1b,id:"minecraft:coal",count:3},{Slot:2b,id:"minecraft:iron_ingot",count:2}]}"#,
    "setblock 6 -61 10 hopper[facing=down]",
];

const HOPPER_CHECKS: &[&str] = &[
    "data get block 6 -60 6",
    "data get block 6 -59 6 Items",
    "data get block 7 -60 6 Items",
    "data get block 6 -60 8 Items",
    "data get block 6 -61 8 Items",
    "data get block 6 -60 10 Items",
    "data get block 6 -61 10 Items",
];

const REMOVING: &[&str] = &[
    r#"setblock 6 -60 -6 furnace[facing=west]{Items:[{Slot:0b,id:"minecraft:raw_gold",count:8},{Slot:2b,id:"minecraft:gold_ingot",count:3}],RecipesUsed:{"minecraft:gold_ingot_from_smelting_raw_gold":3}}"#,
    "setblock 6 -60 -6 air destroy",
    r#"setblock 6 -60 -8 smoker[facing=west]{Items:[{Slot:1b,id:"minecraft:coal",count:5}],RecipesUsed:{"minecraft:cooked_beef":2}}"#,
    "setblock 6 -60 -8 stone",
];

const COOLING: &str = r#"data merge block 2 -60 0 {lit_time_remaining:2,cooking_time_spent:100,Items:[{Slot:0b,id:"minecraft:raw_gold",count:2}]}"#;

const LOADING: &[Click] = &[
    click("picks up the gold", 3, 0, Pickup, &[], ""),
    click("puts the gold in", 0, 0, Pickup, &[], ""),
    click("shifts coal in", 4, 0, QuickMove, &[], ""),
    click("shifts dirt to the hotbar", 10, 0, QuickMove, &[], ""),
    click("shifts the sponge onto the gold", 8, 0, QuickMove, &[], ""),
];

const TAKING: &[Click] = &[
    click("takes the gold ingot", 2, 0, Pickup, &[], ""),
    click("puts the ingot away", 12, 0, Pickup, &[], ""),
];

const SPONGE: &[Click] = &[
    click("shifts the gold out", 0, 0, QuickMove, &[], ""),
    click("takes the coal out", 1, 0, QuickMove, &[], ""),
    click("picks up the sponges", 8, 0, Pickup, &[], ""),
    click("puts one sponge in", 0, 1, Pickup, &[], ""),
    click("puts the other back", 8, 0, Pickup, &[], ""),
    click("picks up the buckets", 6, 0, Pickup, &[], ""),
    click("puts one bucket in the fuel slot", 1, 0, Pickup, &[], ""),
    click("tries a second bucket", 1, 0, Pickup, &[], ""),
    click("puts the bucket back", 6, 0, Pickup, &[], ""),
];

const BLASTING: &[Click] = &[
    click("shifts raw gold in", 9, 0, QuickMove, &[], ""),
    click("shifts the lava bucket in", 7, 0, QuickMove, &[], ""),
    click(
        "shifts sticks in behind the lava",
        11,
        0,
        QuickMove,
        &[],
        "",
    ),
];

const SMOKING: &[Click] = &[
    click("shifts beef in", 5, 0, QuickMove, &[], ""),
    click("shifts sticks in", 11, 0, QuickMove, &[], ""),
];

fn open(session: &mut Session, hand: &Sequence, label: &str, pos: [i32; 3]) {
    session.step(
        label,
        &[hand.click(MAIN_HAND, pos, Direction::West, SIDE)],
        STEP,
    );
}

fn close(session: &mut Session, label: &str) {
    let container = session.transcript.container;
    session.step(label, &[play::container_close(container)], STEP);
}

fn display(name: &str) -> i32 {
    let recipes = super::normalize::vanilla_recipes();
    let id = recipes.id_of(name).expect("the test names vanilla recipes");
    recipes.recipe(id).displays.start as i32
}

fn place(session: &mut Session, label: &str, recipe: &str, all: bool) {
    let container = session.transcript.container;
    session.step(
        label,
        &[play::place_recipe(container, display(recipe), all)],
        STEP,
    );
}

fn furnace(session: &mut Session, hand: &Sequence) {
    open(session, hand, "opens the furnace", FURNACE);
    container_clicks(session, LOADING);
    run(session, &["tick step 4"]);
    run(
        session,
        &[
            "data merge block 2 -60 0 {cooking_time_spent:199}",
            "tick step 1",
        ],
    );
    container_clicks(session, TAKING);
    run(
        session,
        &[
            "data merge block 2 -60 0 {cooking_time_spent:199}",
            "tick step 1",
        ],
    );
    container_clicks(
        session,
        &[click("shifts the ingot out", 2, 0, QuickMove, &[], "")],
    );
    container_clicks(session, SPONGE);
    run(
        session,
        &[
            "data merge block 2 -60 0 {cooking_time_spent:199}",
            "tick step 1",
        ],
    );
    container_clicks(
        session,
        &[click(
            "shifts the water bucket out",
            1,
            0,
            QuickMove,
            &[],
            "",
        )],
    );
    run(session, &[COOLING, "tick step 4"]);
    close(session, "closes the furnace");
}

fn recipes(session: &mut Session, hand: &Sequence) {
    run(session, &["recipe give @s *"]);
    open(session, hand, "opens the furnace for the book", FURNACE);
    place(
        session,
        "places raw gold",
        "minecraft:gold_ingot_from_smelting_raw_gold",
        false,
    );
    place(
        session,
        "places raw gold again",
        "minecraft:gold_ingot_from_smelting_raw_gold",
        false,
    );
    place(
        session,
        "places all raw gold",
        "minecraft:gold_ingot_from_smelting_raw_gold",
        true,
    );
    place(
        session,
        "places beef without any",
        "minecraft:cooked_beef",
        false,
    );
    place(session, "places torches", "minecraft:torch", false);
    place(
        session,
        "places planks without logs",
        "minecraft:oak_planks",
        false,
    );
    close(session, "closes the furnace");
}

fn blast_furnace(session: &mut Session, hand: &Sequence) {
    open(session, hand, "opens the blast furnace", BLAST_FURNACE);
    container_clicks(session, BLASTING);
    run(session, &["tick step 2"]);
    run(
        session,
        &[
            "data merge block 2 -60 2 {cooking_time_spent:99}",
            "tick step 1",
        ],
    );
    container_clicks(
        session,
        &[click("shifts the ingot out", 2, 0, QuickMove, &[], "")],
    );
    close(session, "closes the blast furnace");
}

fn smoker(session: &mut Session, hand: &Sequence) {
    open(session, hand, "opens the smoker", SMOKER);
    container_clicks(session, SMOKING);
    run(session, &["tick step 3"]);
    close(session, "closes the smoker");
    run(
        session,
        &[
            "tick step 2",
            r#"data merge block 2 -60 -2 {CustomName:"Smoked"}"#,
        ],
    );
}

fn hoppers(session: &mut Session) {
    run(session, HOPPERS);
    step_ticks(session, 1);
    run(session, HOPPER_CHECKS);
    step_ticks(session, 20);
    run(session, HOPPER_CHECKS);
    run(
        session,
        &[
            "setblock 6 -61 6 hopper[facing=down]",
            "data merge block 6 -60 6 {cooking_time_spent:199}",
            "tick step 1",
        ],
    );
    run(session, HOPPER_CHECKS);
    step_ticks(session, 9);
    run(session, HOPPER_CHECKS);
    run(
        session,
        &["setblock 9 -60 9 stone", "setblock 9 -60 -9 stone"],
    );
}

fn kitchen(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    session.transcript.scattered_drops = true;
    run(session, SETUP);
    let hand = Sequence::default();
    furnace(session, &hand);
    blast_furnace(session, &hand);
    smoker(session, &hand);
    recipes(session, &hand);
    hoppers(session);
    run(session, REMOVING);
    run(session, &["gamemode spectator"]);
    open(session, &hand, "spectates the blast furnace", BLAST_FURNACE);
    close(session, "closes it as a spectator");
    run(session, &["gamemode survival"]);
}

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "furnaces",
        &[(OPERATOR, kitchen)],
    )
}
