use std::net::SocketAddr;

use super::brewing::{close, open};
use super::commands::{run, step_ticks};
use super::interaction::Sequence;
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

pub const GROUP: &str = "unpacking";
pub const BOX_GROUP: &str = "box-breaking";

const SINGLE: [i32; 3] = [2, -60, 0];
const DOUBLE: [i32; 3] = [2, -60, 2];
const BARREL: [i32; 3] = [2, -60, -1];
const SHULKER: [i32; 3] = [2, -60, -2];
const POT: [i32; 3] = [2, -60, -3];

const SETUP: &[&str] = &[
    "tp @s 0.5 -60 0.5 -90 0",
    "gamemode survival",
    "clear",
    r#"setblock 2 -60 0 chest[facing=west]{LootTable:"minecraft:chests/simple_dungeon",LootTableSeed:5L}"#,
    r#"setblock 2 -60 2 chest[facing=west,type=right]{LootTable:"minecraft:chests/bastion_other",LootTableSeed:11L}"#,
    r#"setblock 2 -60 3 chest[facing=west,type=left]{LootTable:"minecraft:chests/village/village_weaponsmith"}"#,
    r#"setblock 2 -60 -1 barrel[facing=west]{LootTable:"minecraft:chests/shipwreck_map",LootTableSeed:9L}"#,
    r#"setblock 2 -60 -2 shulker_box{LootTable:"minecraft:chests/igloo_chest",LootTableSeed:3L}"#,
    r#"setblock 2 -60 -3 decorated_pot[facing=east]{LootTable:"minecraft:pots/trial_chambers/corridor",LootTableSeed:8L}"#,
    "item replace entity @s weapon.mainhand with stick",
];

const MACHINES: &[&str] = &[
    "tick freeze",
    "setblock -2 -60 0 hopper",
    r#"setblock -2 -59 0 chest{LootTable:"minecraft:chests/simple_dungeon",LootTableSeed:21L}"#,
    r#"setblock -2 -60 2 dispenser[facing=up]{LootTable:"minecraft:dispensers/trial_chambers/water",LootTableSeed:4L}"#,
    "setblock -3 -60 2 redstone_block",
    r#"setblock -4 -60 0 barrel{LootTable:"minecraft:chests/simple_dungeon",LootTableSeed:13L}"#,
    "setblock -5 -60 0 comparator[facing=east]",
];

const BREAKING: &[&str] = &[
    r#"setblock -4 -60 -3 chest{LootTable:"minecraft:chests/abandoned_mineshaft",LootTableSeed:77L}"#,
    "setblock -4 -60 -3 air destroy",
];

const MERGE_TICKS: u64 = 42;
const MERGING: &[&str] = &[
    r#"summon item 10.5 -59 -10.5 {Item:{id:"minecraft:stick",count:3},PickupDelay:200}"#,
    r#"summon item 10.7 -59 -10.5 {Item:{id:"minecraft:stick",count:2},PickupDelay:200}"#,
    r#"summon item 10.5 -60 -12.5 {Item:{id:"minecraft:apple",count:1},PickupDelay:200}"#,
    r#"summon item 10.6 -60 -12.5 {Item:{id:"minecraft:apple",count:4},PickupDelay:200}"#,
];

const CHECKS: &[&str] = &[
    "data get block -2 -60 0",
    "data get block -2 -59 0",
    "data get block -2 -60 2",
    "data get block -4 -60 0",
    "data get block 2 -60 -3",
];

fn unpack(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    session.transcript.scattered_drops = true;
    run(session, SETUP);
    let hand = Sequence::default();
    open(session, &hand, "opens the seeded chest", SINGLE);
    close(session, "closes the seeded chest");
    open(session, &hand, "opens the double chest", DOUBLE);
    close(session, "closes the double chest");
    open(session, &hand, "opens the barrel", BARREL);
    close(session, "closes the barrel");
    open(session, &hand, "opens the shulker box", SHULKER);
    close(session, "closes the shulker box");
    open(session, &hand, "offers the pot a stick", POT);
    run(session, MACHINES);
    step_ticks(session, 10);
    run(session, CHECKS);
    run(session, BREAKING);
}

const BOX: [i32; 3] = [-10, -60, 2];
const BOX_SETUP: &[&str] = &[
    "tick freeze",
    "tp @s -10.5 -60 0.5",
    "gamemode survival",
    "clear",
    "effect give @s haste infinite 255 true",
    "item replace entity @s weapon.mainhand with netherite_pickaxe",
];
const SEEDED_BOX: &str =
    r#"setblock -10 -60 2 shulker_box{LootTable:"minecraft:chests/igloo_chest",LootTableSeed:3L}"#;
const BOX_BREAKS: [(&[&str], &str); 4] = [
    (&[SEEDED_BOX], "mines a shulker box holding loot"),
    (
        &["gamemode creative", SEEDED_BOX],
        "breaks a shulker box holding loot in creative",
    ),
    (
        &[
            r#"setblock -10 -60 2 red_shulker_box{Items:[{Slot:4b,id:"minecraft:apple",count:3}],CustomName:"Lunch"}"#,
        ],
        "breaks a filled shulker box in creative",
    ),
    (
        &["setblock -10 -60 2 shulker_box"],
        "breaks an empty shulker box in creative",
    ),
];

fn break_boxes(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    session.transcript.scattered_drops = true;
    let operator = Sequence::default();
    run(session, BOX_SETUP);
    for (commands, label) in BOX_BREAKS {
        run(session, commands);
        session.answered(label, &[operator.start(BOX)]);
        run(session, &["kill @e[type=item]"]);
    }
    run(session, MERGING);
    step_ticks(session, MERGE_TICKS);
    run(session, &["effect clear @s", "tick unfreeze"]);
}

pub fn compare_boxes(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        BOX_GROUP,
        &[(OPERATOR, break_boxes)],
    )
}

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios((vanilla, None), (ours, None), GROUP, &[(OPERATOR, unpack)])
}
