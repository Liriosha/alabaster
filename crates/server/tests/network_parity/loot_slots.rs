use std::path::Path;

use super::commands::run;
use super::datapacks::{add_later, run_reloading};
use super::join::Session;
use super::loot::run_giving;
use super::pair::Pair;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

const GROUP: &str = "loot-slots";
const FILLERS: &[&str] = &[
    "item replace entity @s hotbar.0 with diamond 3",
    "item replace entity @s hotbar.4 with bundle[bundle_contents=[{id:\"minecraft:apple\",count:2},{id:\"minecraft:stick\"}]]",
    "item replace entity @s inventory.0 with shulker_box[container=[{slot:0,item:{id:\"minecraft:emerald\",count:4}},{slot:3,item:{id:\"minecraft:diamond\"}}]]",
    "item replace entity @s armor.head with diamond_helmet",
    "item replace entity @s weapon.offhand with diamond 2",
    "item replace entity @s enderchest.3 with gold_ingot 5",
];
const PLAYER_TABLES: &[&str] = &[
    "hotbar",
    "armor",
    "everything",
    "pocket",
    "bundled",
    "diamonds",
    "any_two",
    "first_items",
    "nothing",
    "ender",
    "held",
    "contents_of_this",
    "gear",
    "horse",
    "crafting",
    "inline",
    "counted",
    "weighted",
    "wrong_holder",
];
const QUIET_TABLES: &[&str] = &["nothing", "held", "horse", "crafting", "wrong_holder"];
const QUIET: &[&str] = &[
    "item replace entity @s enderchest.3 with gold_ingot 5",
    "execute as @e[tag=stand] run loot give @p loot slots:hotbar",
    "execute as @e[tag=cart] run loot give @p loot slots:contents_of_this",
    "loot give @s mine 10 -60 10",
    "item replace entity @s hotbar.6 from entity @s slots:nothing",
    "item replace entity @s hotbar.6 from entity @s {type:\"minecraft:empty\"}",
    "item replace entity @s hotbar.6 from entity @s slots:missing",
    "item replace entity @s hotbar.6 from entity @s {type:\"minecraft:limit_slots\",limit:0,slot_source:\"slots:hotbar\"}",
    "item replace entity @s hotbar.5 from entity @e[tag=stand,limit=1] slots:held",
    "item replace entity @s hotbar.4 from entity @e[tag=drop,limit=1] contents",
    "item replace entity @s hotbar.3 from block 8 -60 8 slots:held",
    "item replace entity @s slots:hotbar with stick",
    "item replace entity @s {type:\"minecraft:slot_range\",slots:\"mob.inventory.0\"} with stick",
];
const WORLD: &[&str] = &[
    "clear @s",
    "gamerule random_tick_speed 0",
    "forceload add 0 0",
    "summon armor_stand 3 -60 3 {Tags:[\"stand\"],NoGravity:1b,equipment:{head:{id:\"minecraft:golden_helmet\"},mainhand:{id:\"minecraft:iron_sword\"}}}",
    "execute as @e[tag=stand] run loot give @p loot slots:armor",
    "execute as @e[tag=stand] run loot give @p loot slots:gear",
    "execute as @e[tag=stand] run loot give @p loot slots:hotbar",
    "summon item 4 -60 4 {Tags:[\"drop\"],NoGravity:1b,PickupDelay:32767,Item:{id:\"minecraft:emerald\",count:2}}",
    "execute as @e[tag=drop] run loot give @p loot slots:contents_of_this",
    "summon chest_minecart 6 -60 6 {Tags:[\"cart\"],NoGravity:1b,Items:[{Slot:1b,id:\"minecraft:coal\",count:7}]}",
    "execute as @e[tag=cart] run loot give @p loot slots:cart",
    "execute as @e[tag=cart] run loot give @p loot slots:contents_of_this",
    "setblock 8 -60 8 barrel{Items:[{Slot:2b,id:\"minecraft:apple\",count:9}]}",
    "loot give @s mine 8 -60 8",
    "setblock 9 -60 9 chiseled_bookshelf{Items:[{Slot:0b,id:\"minecraft:book\",count:1}]}",
    "loot give @s mine 9 -60 9",
    "setblock 10 -60 10 campfire",
    "loot give @s mine 10 -60 10",
    "summon chest_minecart 20 -60 20 {Tags:[\"packed\"],NoGravity:1b,UUID:[I;1,2,3,7],LootTable:\"minecraft:chests/simple_dungeon\",LootTableSeed:11L}",
    "execute as @e[tag=packed] run loot give @p loot slots:cart",
    "data get entity @e[tag=packed,limit=1] Items",
    "summon chest_minecart 24 -60 20 {Tags:[\"sequenced\"],NoGravity:1b,UUID:[I;1,2,3,8],LootTable:\"minecraft:chests/simple_dungeon\"}",
    "execute as @e[tag=sequenced] run loot give @p loot slots:cart",
    "data get entity @e[tag=sequenced,limit=1] Items",
    "setblock 28 -60 20 barrel{LootTable:\"minecraft:chests/simple_dungeon\",LootTableSeed:12L}",
    "loot give @s mine 28 -60 20",
    "data get block 28 -60 20 Items",
];
const UNDRESS: &[&str] = &["clear @s"];
const COMMANDS: &[&str] = &[
    "clear @s",
    "item replace entity @s hotbar.0 with diamond 3",
    "item replace entity @s armor.head with diamond_helmet",
    "item replace entity @s inventory.0 with shulker_box[container=[{slot:0,item:{id:\"minecraft:emerald\",count:4}}]]",
    "item replace entity @s hotbar.8 from entity @s slots:diamonds",
    "item replace entity @s hotbar.7 from entity @s {type:\"minecraft:slot_range\",source:\"this\",slots:\"armor.head\"}",
    "item replace entity @s hotbar.6 from entity @s slots:nothing",
    "item replace entity @s hotbar.6 from entity @s {type:\"minecraft:empty\"}",
    "item replace entity @s hotbar.6 from entity @s slots:missing",
    "item replace entity @s hotbar.6 from entity @s {type:\"minecraft:limit_slots\",limit:0,slot_source:\"slots:hotbar\"}",
    "item replace entity @s hotbar.6 from entity @s [{type:\"minecraft:slot_range\",source:\"this\",slots:\"enderchest.3\"}]",
    "item replace entity @s hotbar.5 from entity @e[tag=stand,limit=1] armor.head",
    "item replace entity @s hotbar.5 from entity @e[tag=stand,limit=1] slots:held",
    "item replace entity @s hotbar.4 from entity @e[tag=drop,limit=1] contents",
    "item replace entity @s hotbar.3 from block 8 -60 8 slots:held",
    "setblock 8 -60 8 barrel{Items:[{Slot:2b,id:\"minecraft:apple\",count:9}]}",
    "item replace entity @s hotbar.3 from block 8 -60 8 {type:\"minecraft:filtered\",item_filter:{items:\"minecraft:apple\"},slot_source:{type:\"minecraft:slot_range\",slots:\"container.*\"}}",
    "execute if items entity @s slots:diamonds minecraft:diamond",
    "execute if items entity @s slots:pocket *",
    "execute if items entity @s slots:nothing *",
    "execute if items block 8 -60 8 slots:held *",
    "execute if items block 8 -60 8 {type:\"minecraft:slot_range\",slots:\"container.*\"} minecraft:apple",
    "execute if slots entity @s slots:everything",
    "execute if slots entity @s slots:diamonds",
    "execute if slots entity @s slots:any_two",
    "execute if slots entity @s slots:pocket",
    "execute if slots entity @e[tag=cart] slots:held",
    "execute if slots block 8 -60 8 slots:held",
    "execute if slots block 9 -60 9 slots:block",
    "summon chest_minecart 7 -60 7 {Tags:[\"looted\"],NoGravity:1b,LootTable:\"minecraft:chests/simple_dungeon\",LootTableSeed:7L}",
    "summon chest_minecart 7 -60 9 {Tags:[\"unread\"],NoGravity:1b,LootTable:\"minecraft:chests/simple_dungeon\",LootTableSeed:8L}",
    "execute if items entity @e[tag=looted] container.* *",
    "execute if items entity @e[tag=unread] {type:\"minecraft:limit_slots\",limit:0,slot_source:{type:\"minecraft:slot_range\",slots:\"container.*\"}} *",
    "execute if items entity @e[tag=unread] container.* minecraft:bone",
    "item replace entity @s hotbar.2 with stick 2",
    "item replace entity @s slots:hotbar with stick",
    "item replace entity @s {type:\"minecraft:slot_range\",slots:\"mob.inventory.0\"} with stick",
];
const WRITES: &[&str] = &[
    "clear @s",
    "item replace entity @s hotbar.0 with diamond 3",
    "item replace entity @s hotbar.1 with stick",
    "item replace entity @s inventory.0 with shulker_box[container=[{slot:0,item:{id:\"minecraft:emerald\",count:4}},{slot:3,item:{id:\"minecraft:diamond\"}}]]",
    "item replace entity @s hotbar.4 with bundle[bundle_contents=[{id:\"minecraft:apple\",count:2}]]",
    "item replace entity @s {type:\"minecraft:filtered\",item_filter:{items:\"minecraft:diamond\"},slot_source:\"slots:hotbar\"} with gold_ingot 2",
    "item replace entity @s {type:\"minecraft:limit_slots\",limit:2,slot_source:{type:\"minecraft:slot_range\",slots:\"hotbar.*\"}} with apple",
    "item replace entity @s [{type:\"minecraft:limit_slots\",limit:1,slot_source:{type:\"minecraft:slot_range\",slots:\"hotbar.5\"}},{type:\"minecraft:limit_slots\",limit:1,slot_source:{type:\"minecraft:slot_range\",slots:\"hotbar.6\"}}] with torch",
    "item replace entity @s {type:\"minecraft:contents\",component:\"minecraft:container\",slot_source:{type:\"minecraft:slot_range\",slots:\"inventory.0\"}} with dirt 3",
    "item override entity @s {type:\"minecraft:contents\",component:\"minecraft:container\",slot_source:{type:\"minecraft:slot_range\",slots:\"inventory.0\"}} with stone",
    "item replace entity @s {type:\"minecraft:contents\",component:\"minecraft:bundle_contents\",slot_source:{type:\"minecraft:slot_range\",slots:\"hotbar.4\"}} with diamond_sword",
    "item replace entity @s {type:\"minecraft:contents\",component:\"minecraft:bundle_contents\",slot_source:{type:\"minecraft:slot_range\",slots:\"hotbar.4\"}} with ender_pearl 16",
    "item replace entity @s {type:\"minecraft:contents\",component:\"minecraft:container\",slot_source:{type:\"minecraft:slot_range\",slots:\"hotbar.1\"}} with emerald",
    "item modify entity @s hotbar.0 {type:\"minecraft:set_count\",count:5}",
    "item modify entity @s slots:hotbar {type:\"minecraft:set_name\",name:\"Named\"}",
    "item modify entity @s {type:\"minecraft:contents\",component:\"minecraft:container\",slot_source:{type:\"minecraft:slot_range\",slots:\"inventory.0\"}} {type:\"minecraft:set_count\",count:9}",
    "item modify entity @s armor.head {type:\"minecraft:set_count\",count:2}",
    "item replace entity @s armor.head with diamond_helmet",
    "item modify entity @s armor.head {type:\"minecraft:set_item\",item:\"minecraft:stick\"}",
    "item modify entity @s hotbar.0 slots:doubled",
    "item modify entity @s hotbar.0 slots:missing_modifier",
    "item replace entity @s hotbar.2 from entity @s hotbar.0 slots:doubled",
    "setblock 12 -60 12 barrel{Items:[{Slot:0b,id:\"minecraft:apple\",count:3}]}",
    "item modify block 12 -60 12 container.* {type:\"minecraft:set_count\",count:10}",
    "item modify block 12 -60 12 container.5 {type:\"minecraft:set_count\",count:10}",
    "item replace block 12 -60 12 {type:\"minecraft:slot_range\",source:\"this\",slots:\"hotbar.3\"} with dirt",
    "item replace block 12 -60 12 container.1 from entity @s hotbar.0 {type:\"minecraft:set_count\",count:1}",
    "data get block 12 -60 12 Items",
    "summon armor_stand 13 -60 13 {Tags:[\"dummy\"],NoGravity:1b,UUID:[I;1,2,3,4]}",
    "item replace entity @e[tag=dummy] armor.head with diamond_helmet",
    "item replace entity @e[tag=dummy] armor.chest with stick",
    "item replace entity @e[tag=dummy] armor.body with diamond",
    "item replace entity @e[tag=dummy] weapon.mainhand with iron_sword",
    "item modify entity @e[tag=dummy] weapon.mainhand {type:\"minecraft:set_name\",name:\"Blade\"}",
    "execute if items entity @e[tag=dummy] armor.head minecraft:diamond_helmet",
    "execute if items entity @e[tag=dummy] weapon.mainhand *[custom_name]",
    "summon chest_minecart 14 -60 14 {Tags:[\"wagon\"],NoGravity:1b,UUID:[I;1,2,3,5],LootTable:\"minecraft:chests/simple_dungeon\",LootTableSeed:3L}",
    "item replace entity @e[tag=wagon] container.0 with diamond 64",
    "execute if items entity @e[tag=wagon] container.* *",
    "summon item 15 -60 15 {Tags:[\"loose\"],NoGravity:1b,PickupDelay:32767,UUID:[I;1,2,3,6],Item:{id:\"minecraft:apple\"}}",
    "item replace entity @e[tag=loose] contents with gold_ingot 5",
    "execute if items entity @e[tag=loose] contents minecraft:gold_ingot",
    "data get entity @s Inventory",
];
const WRITES_GIVING: &[&str] = &[
    "item replace entity @s hotbar.0 with diamond 3",
    "item replace entity @s hotbar.1 with stick",
    "item replace entity @s inventory.0 with shulker_box[container=[{slot:0,item:{id:\"minecraft:emerald\",count:4}},{slot:3,item:{id:\"minecraft:diamond\"}}]]",
    "item replace entity @s hotbar.4 with bundle[bundle_contents=[{id:\"minecraft:apple\",count:2}]]",
    "item replace entity @s {type:\"minecraft:filtered\",item_filter:{items:\"minecraft:diamond\"},slot_source:\"slots:hotbar\"} with gold_ingot 2",
    "item replace entity @s {type:\"minecraft:limit_slots\",limit:2,slot_source:{type:\"minecraft:slot_range\",slots:\"hotbar.*\"}} with apple",
    "item replace entity @s [{type:\"minecraft:limit_slots\",limit:1,slot_source:{type:\"minecraft:slot_range\",slots:\"hotbar.5\"}},{type:\"minecraft:limit_slots\",limit:1,slot_source:{type:\"minecraft:slot_range\",slots:\"hotbar.6\"}}] with torch",
    "item replace entity @s {type:\"minecraft:contents\",component:\"minecraft:container\",slot_source:{type:\"minecraft:slot_range\",slots:\"inventory.0\"}} with dirt 3",
    "item override entity @s {type:\"minecraft:contents\",component:\"minecraft:container\",slot_source:{type:\"minecraft:slot_range\",slots:\"inventory.0\"}} with stone",
    "item replace entity @s {type:\"minecraft:contents\",component:\"minecraft:bundle_contents\",slot_source:{type:\"minecraft:slot_range\",slots:\"hotbar.4\"}} with diamond_sword",
    "item replace entity @s {type:\"minecraft:contents\",component:\"minecraft:bundle_contents\",slot_source:{type:\"minecraft:slot_range\",slots:\"hotbar.4\"}} with ender_pearl 16",
    "item replace entity @s {type:\"minecraft:contents\",component:\"minecraft:container\",slot_source:{type:\"minecraft:slot_range\",slots:\"hotbar.1\"}} with emerald",
    "item modify entity @s hotbar.0 {type:\"minecraft:set_count\",count:5}",
    "item modify entity @s slots:hotbar {type:\"minecraft:set_name\",name:\"Named\"}",
    "item modify entity @s {type:\"minecraft:contents\",component:\"minecraft:container\",slot_source:{type:\"minecraft:slot_range\",slots:\"inventory.0\"}} {type:\"minecraft:set_count\",count:9}",
    "item replace entity @s armor.head with diamond_helmet",
    "item modify entity @s hotbar.0 slots:doubled",
    "item replace entity @s hotbar.2 from entity @s hotbar.0 slots:doubled",
    "item replace block 12 -60 12 {type:\"minecraft:slot_range\",source:\"this\",slots:\"hotbar.3\"} with dirt",
];
const LOOPED: &[&str] = &["clear @s", "reload", "loot give @s loot slots:hotbar"];
const BROKEN: &[&str] = &["clear @s", "reload", "loot give @s loot slots:hotbar"];

pub fn compare(pair: &mut Pair) -> Vec<String> {
    let (vanilla, ours) = pair.addresses();
    let dirs = [pair.vanilla.dir.clone(), pair.ours.dir.clone()];
    let servers: [&Path; 2] = [dirs[0].as_path(), dirs[1].as_path()];
    let mut failures = compare_scenarios(
        (vanilla, None),
        (ours, None),
        "slot loot",
        &[(OPERATOR, player)],
    );
    failures.extend(compare_scenarios(
        (vanilla, None),
        (ours, None),
        "slot loot in the world",
        &[(OPERATOR, world)],
    ));
    failures.extend(compare_scenarios(
        (vanilla, None),
        (ours, None),
        "slot sources in commands",
        &[(OPERATOR, commands)],
    ));
    failures.extend(compare_scenarios(
        (vanilla, None),
        (ours, None),
        "slot writes",
        &[(OPERATOR, |session: &mut Session| {
            run_giving(session, WRITES, WRITES_GIVING)
        })],
    ));
    add_later(GROUP, "looped", servers);
    failures.extend(compare_scenarios(
        (vanilla, None),
        (ours, None),
        "looped slot sources",
        &[(OPERATOR, looped)],
    ));
    add_later(GROUP, "broken", servers);
    failures.extend(compare_scenarios(
        (vanilla, None),
        (ours, None),
        "broken slot sources",
        &[(OPERATOR, broken)],
    ));
    failures
}

fn player(session: &mut Session) {
    let tables: Vec<String> = PLAYER_TABLES
        .iter()
        .map(|table| format!("loot give @s loot slots:{table}"))
        .collect();
    let mut commands: Vec<&str> = FILLERS.to_vec();
    commands.extend(tables.iter().map(String::as_str));
    let quiet: Vec<String> = QUIET_TABLES
        .iter()
        .map(|table| format!("loot give @s loot slots:{table}"))
        .collect();
    let given: Vec<&str> = commands
        .iter()
        .copied()
        .filter(|command| gives(command) && !quiet.iter().any(|known| known == command))
        .collect();
    run_giving(session, &commands, &given);
    run(session, UNDRESS);
}

fn world(session: &mut Session) {
    let given: Vec<&str> = WORLD
        .iter()
        .copied()
        .filter(|command| command.contains("loot give") && gives(command))
        .collect();
    run_giving(session, WORLD, &given);
}

fn commands(session: &mut Session) {
    let given: Vec<&str> = COMMANDS
        .iter()
        .copied()
        .filter(|command| command.starts_with("item") && gives(command))
        .collect();
    run_giving(session, COMMANDS, &given);
    run(session, UNDRESS);
}

fn gives(command: &str) -> bool {
    (command.starts_with("loot") || command.starts_with("item") || command.contains("loot give"))
        && !QUIET.contains(&command)
}

fn looped(session: &mut Session) {
    run_reloading(session, LOOPED);
}

fn broken(session: &mut Session) {
    run_reloading(session, BROKEN);
}
