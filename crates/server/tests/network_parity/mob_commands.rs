use std::net::SocketAddr;
use std::time::Duration;

use super::farm::{alone, commands, freeze};
use super::party::{Party, compare_parties};

pub const GROUP: &str = "mob-commands";
const SETTLE: Duration = Duration::from_millis(1500);
const SYNC_STEP: &str = "tick step 3";
const FLUSH_STEP: &[&str] = &["tick step 3"];

const SETUP: &[&str] = &[
    "gamerule advance_time false",
    "time set midnight",
    "fill ~1 ~-1 ~-5 ~10 ~-1 ~5 minecraft:stone",
];
const CROWD: &[&str] = &[
    r#"summon villager ~3 ~ ~ {NoAI:1b,Silent:1b,PersistenceRequired:1b,UUID:[I;9,4,1,1],Tags:["villager"]}"#,
    r#"summon wandering_trader ~3 ~ ~3 {NoAI:1b,Silent:1b,PersistenceRequired:1b,UUID:[I;9,4,1,2],Tags:["trader"]}"#,
    r#"summon piglin ~6 ~ ~ {NoAI:1b,Silent:1b,PersistenceRequired:1b,IsImmuneToZombification:1b,UUID:[I;9,4,1,3],Tags:["piglin"]}"#,
    r#"summon pillager ~6 ~ ~3 {NoAI:1b,Silent:1b,PersistenceRequired:1b,UUID:[I;9,4,1,4],Tags:["pillager"]}"#,
    r#"summon zombie ~6 ~ ~-3 {NoAI:1b,Silent:1b,PersistenceRequired:1b,UUID:[I;9,4,1,5],Tags:["zombie"]}"#,
    r#"summon arrow ~3 ~2 ~-3 {NoGravity:1b,UUID:[I;9,4,1,6],Tags:["arrow"]}"#,
    r#"summon small_fireball ~8 ~2 ~-3 {NoGravity:1b,acceleration_power:0.0d,UUID:[I;9,4,1,7],Tags:["fireball"]}"#,
];
const INVENTORIES: &[&str] = &[
    "item replace entity @e[tag=villager] mob.inventory.0 with minecraft:wheat 5",
    "item replace entity @e[tag=villager] mob.inventory.7 with minecraft:bread 70",
    "item replace entity @e[tag=trader] mob.inventory.3 with minecraft:emerald",
    "item replace entity @e[tag=piglin] mob.inventory.2 with minecraft:gold_ingot 3",
    "item replace entity @e[tag=pillager] mob.inventory.4 with minecraft:arrow 3",
    "item replace entity @e[tag=pillager] mob.inventory.5 with minecraft:arrow 3",
    "item replace entity @e[tag=zombie] mob.inventory.0 with minecraft:arrow 3",
    "item modify entity @e[tag=villager] mob.inventory.0 {type:\"minecraft:set_count\",count:9}",
    "execute if items entity @e[tag=villager] mob.inventory.* minecraft:wheat",
    "execute if items entity @e[tag=piglin] mob.inventory.2 minecraft:gold_ingot",
    "item replace entity @e[tag=zombie] weapon.offhand from entity @e[tag=villager,limit=1] mob.inventory.7",
    "item replace entity @e[tag=pillager] mob.inventory.* from entity @e[tag=piglin,limit=1] mob.inventory.2",
];
const PROJECTILES: &[&str] = &[
    "item replace entity @e[tag=arrow] contents with minecraft:tipped_arrow[potion_contents={potion:\"minecraft:poison\"}] 4",
    "data get entity @e[tag=arrow,limit=1] item",
    "item replace entity @e[tag=arrow] contents with minecraft:air",
    "data get entity @e[tag=arrow,limit=1] item",
    "item replace entity @e[tag=fireball] contents with minecraft:snowball 5",
    "data get entity @e[tag=fireball,limit=1] Item",
    "item replace entity @e[tag=fireball] contents with minecraft:air",
    "data get entity @e[tag=fireball,limit=1] Item",
];
const HANDS: &[&str] = &[
    "item replace entity @e[tag=zombie] weapon.mainhand with minecraft:diamond_sword",
    "enchant @e[tag=zombie] minecraft:sharpness 2",
    "enchant @e[tag=zombie] minecraft:sharpness 3",
    "enchant @e[tag=villager] minecraft:sharpness",
    "enchant @e[tag=arrow] minecraft:sharpness",
    "enchant @e[tag=zombie,tag=!zombie] minecraft:sharpness",
    "enchant @e[type=!player] minecraft:sharpness",
    "swing @e[tag=zombie]",
    "swing @e[tag=piglin] offhand",
    "swing @e[tag=villager] mainhand stab 9",
    "swing @e[tag=arrow]",
    "swing @e[tag=!villager,type=!player]",
    "execute as @e[tag=zombie] run loot give @p mine ~ ~-1 ~ mainhand",
    "execute as @e[tag=arrow] run loot give @p mine ~ ~-1 ~ mainhand",
];
const LOOTS: &[&str] = &[
    "loot replace entity @e[tag=villager] mob.inventory.1 2 loot {pools:[{rolls:1,entries:[{type:\"minecraft:item\",name:\"minecraft:apple\"}]}]}",
    "loot replace entity @e[tag=zombie] armor.chest loot {pools:[{rolls:1,entries:[{type:\"minecraft:item\",name:\"minecraft:stick\"}]}]}",
    "loot replace entity @e[tag=zombie] armor.head loot {pools:[{rolls:1,entries:[{type:\"minecraft:item\",name:\"minecraft:iron_helmet\"}]}]}",
    "loot replace entity @e[tag=arrow] contents loot {pools:[{rolls:1,entries:[{type:\"minecraft:item\",name:\"minecraft:spectral_arrow\"}]}]}",
    "loot replace entity @e[tag=trader] weapon.mainhand loot {pools:[{rolls:1,entries:[{type:\"minecraft:item\",name:\"minecraft:milk_bucket\"}]}]}",
];
const CONTENTS: &[&str] = &[
    "execute if items entity @e[tag=pillager] {type:\"minecraft:contents\",component:\"minecraft:container\",slot_source:{type:\"minecraft:slot_range\",slots:\"weapon.offhand\"}} *",
    "item replace entity @e[tag=zombie] {type:\"minecraft:contents\",component:\"minecraft:container\",slot_source:{type:\"minecraft:slot_range\",slots:\"armor.legs\"}} with minecraft:emerald 2",
    "execute if items entity @e[tag=pillager] {type:\"minecraft:contents\",component:\"minecraft:container\",slot_source:{type:\"minecraft:slot_range\",slots:\"weapon.offhand\"}} minecraft:emerald",
    "item replace entity @e[tag=villager] mob.inventory.6 from entity @e[tag=trader,limit=1] {type:\"minecraft:contents\",component:\"minecraft:container\",slot_source:{type:\"minecraft:slot_range\",slots:\"mob.inventory.0\"}}",
    "data get entity @e[tag=zombie,limit=1] equipment",
];
const DAMAGES: &[&str] = &[
    "damage @e[tag=arrow,limit=1] 1",
    "damage @e[tag=fireball,limit=1] 1 minecraft:generic",
];
const LOOKS: &[&str] = &[
    "data get entity @e[tag=villager,limit=1] Inventory",
    "data get entity @e[tag=trader,limit=1] Inventory",
    "data get entity @e[tag=piglin,limit=1] Inventory",
    "data get entity @e[tag=pillager,limit=1] Inventory",
    "data get entity @e[tag=zombie,limit=1] equipment",
    "data get entity @e[tag=trader,limit=1] equipment",
    "data get entity @e[tag=zombie,limit=1] drop_chances",
    "data get entity @e[tag=arrow,limit=1] item",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), GROUP, crowd)
}

fn crowd(party: &mut Party<'_>) {
    alone(party);
    commands(party, SETUP, SETTLE);
    freeze(party);
    for summon in CROWD {
        commands(party, &[summon, SYNC_STEP], SETTLE);
    }
    for scene in [INVENTORIES, PROJECTILES, HANDS, LOOTS, CONTENTS, DAMAGES] {
        commands(party, scene, SETTLE);
        commands(party, FLUSH_STEP, SETTLE);
    }
    commands(party, LOOKS, SETTLE);
}
