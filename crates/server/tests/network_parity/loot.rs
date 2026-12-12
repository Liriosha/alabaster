use std::net::SocketAddr;

use calcite_data::packets::play::clientbound as play_out;
use calcite_protocol::play;

use super::commands::{run, suggest};
use super::datapacks::run_reloading;
use super::drops::picks_up;
use super::join::Session;
use super::normalize::hex;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;
use super::waits::STEP;

const SETUP: &[&str] = &[
    "gamerule random_tick_speed 0",
    "setblock ~2 ~ ~ oak_leaves[persistent=true]",
    "setblock ~2 ~ ~2 gravel",
    "setblock ~-2 ~ ~ chest",
];
const SLOT_FILLERS: &[&str] = &[
    "item replace entity @s weapon.offhand with shears",
    "loot give @s mine ~ ~-1 ~",
    "loot give @s mine ~ ~-1 ~ diamond_shovel[enchantments={silk_touch:1}]",
    "loot give @s mine ~ ~-1 ~ mainhand",
    "loot give @s mine ~2 ~ ~ offhand",
    "loot give @s mine ~2 ~ ~",
    "loot give @s mine ~2 ~ ~2",
    "loot give @s mine ~2 ~ ~2 diamond_shovel[enchantments={fortune:3}]",
    "execute positioned ~ ~-2 ~ run loot give @s mine ~ ~ ~",
    "loot replace entity @s hotbar.3 mine ~ ~-1 ~",
    "loot replace entity @s armor.head mine ~ ~-1 ~",
    "loot replace entity @s container.10 3 mine ~ ~-1 ~",
    "loot give @s kill @e[tag=loot,limit=1]",
    "loot give @s fish minecraft:blocks/dirt ~ ~ ~",
    "loot give @s fish minecraft:blocks/stone ~ ~ ~ diamond_pickaxe[enchantments={silk_touch:1}]",
    "item replace entity @s hotbar.8 from block ~-4 ~ ~ container.0",
];
const LOOT_COMMANDS: &[&str] = &[
    "item replace entity @s weapon.offhand with shears",
    "loot give @s mine ~ ~-1 ~",
    "loot give @s mine ~ ~-1 ~ diamond_shovel[enchantments={silk_touch:1}]",
    "loot give @s mine ~ ~-1 ~ mainhand",
    "loot give @s mine ~2 ~ ~ offhand",
    "loot give @s mine ~2 ~ ~",
    "loot give @s mine ~2 ~ ~2",
    "loot give @s mine ~2 ~ ~2 diamond_shovel[enchantments={fortune:3}]",
    "loot give @s mine ~ ~ ~",
    "loot give @s mine ~ ~ ~ offhand",
    "loot give Nobody mine ~ ~-1 ~",
    "loot give @s mine 1000 0 1000",
    "loot give @s mine ~ 400 ~",
    "loot give @s mine ~ ~-1 ~ nope",
    "loot give @s mine ~ ~-1 ~ stone 2",
    "execute positioned ~ ~-2 ~ run loot give @s mine ~ ~ ~",
    "loot insert ~1 ~ ~ mine ~ ~-1 ~",
    "loot insert ~-2 ~ ~ mine ~ ~-1 ~",
    "loot insert ~-2 ~ ~ mine ~ ~-1 ~",
    "loot replace block ~-2 ~ ~ container.0 mine ~2 ~ ~ offhand",
    "loot replace block ~-2 ~ ~ container.5 2 mine ~ ~-1 ~",
    "loot replace block ~-2 ~ ~ container.30 mine ~ ~-1 ~",
    "loot replace block ~-2 ~ ~ weapon mine ~ ~-1 ~",
    "loot replace block ~1 ~ ~ container.0 mine ~ ~-1 ~",
    "loot replace entity @s hotbar.3 mine ~ ~-1 ~",
    "loot replace entity @s armor.feet mine ~ ~-1 ~",
    "loot replace entity @s armor.head mine ~ ~-1 ~",
    "loot replace entity @s container.10 3 mine ~ ~-1 ~",
    "loot replace entity @s container.10 0 mine ~ ~-1 ~",
    "loot replace entity @s slot.nope mine ~ ~-1 ~",
    "loot replace entity @s container.* mine ~ ~-1 ~",
    "summon pig ~4 ~ ~4 {NoAI:1b,Silent:1b,DeathLootTable:\"minecraft:blocks/dirt\",Tags:[\"loot\"]}",
    "loot give @s kill @e[tag=loot,limit=1]",
    "loot give @s kill @s",
    "loot give @s fish minecraft:blocks/dirt ~ ~ ~",
    "loot give @s fish minecraft:blocks/stone ~ ~ ~ diamond_pickaxe[enchantments={silk_touch:1}]",
    "loot insert ~-2 ~ ~ kill @e[tag=loot,limit=1]",
    "summon marker ~4 ~ ~4 {UUID:[I;0,0,3,1],Tags:[\"lootless\"]}",
    "loot give @s kill @e[tag=lootless,limit=1]",
    "summon item ~4 ~ ~4 {UUID:[I;0,0,3,2],NoGravity:1b,PickupDelay:32767s,Item:{id:\"minecraft:stone\"},Tags:[\"lootless\"]}",
    "loot give @s kill @e[type=item,tag=lootless,limit=1]",
    "kill @e[tag=lootless]",
    "setblock ~-4 ~ ~ jukebox",
    "loot insert ~-4 ~ ~ mine ~ ~-1 ~",
    "item replace block ~-4 ~ ~ container.0 with stone",
    "data get block ~-4 ~ ~",
    "item replace entity @s hotbar.8 from block ~-4 ~ ~ container.0",
    "loot insert ~-4 ~ ~ mine ~ ~-1 ~",
    "setblock ~-6 ~ ~ lectern",
    "item replace block ~-6 ~ ~ container.0 with stone",
    "loot replace block ~-2 ~ ~ container.26 3 mine ~ ~-1 ~",
    "data get block ~-2 ~ ~ Items[{Slot:26b}]",
    "setblock ~-8 ~ ~ furnace",
    "loot replace block ~-8 ~ ~ container.1 2 mine ~ ~-1 ~",
    "loot replace block ~-8 ~ ~ container.2 2 mine ~ ~-1 ~",
    "data get block ~-8 ~ ~ Items",
    "loot replace block ~-4 ~ ~ container.0 3 mine ~ ~-1 ~",
    "setblock ~-10 ~ ~ shulker_box",
    "setblock ~-12 ~ ~ red_shulker_box",
    "loot insert ~-10 ~ ~ mine ~-12 ~ ~",
    "loot replace block ~-10 ~ ~ container.0 mine ~-12 ~ ~",
    "loot insert ~-10 ~ ~ mine ~ ~-1 ~",
    "data get block ~-10 ~ ~ Items",
    "setblock ~-14 ~ ~ brewing_stand",
    "loot insert ~-14 ~ ~ mine ~ ~-1 ~",
    "data get block ~-14 ~ ~ Items",
    "setblock ~-16 ~ ~ hopper",
    "loot insert ~-16 ~ ~ mine ~ ~-1 ~",
    "loot insert ~-16 ~ ~ mine ~-12 ~ ~",
    "data get block ~-16 ~ ~ Items",
    "scoreboard objectives add loot_slots dummy",
    "execute store result score past loot_slots run loot replace block ~-2 ~ ~ container.26 3 mine ~ ~-1 ~",
    "scoreboard players get past loot_slots",
];
const LOOT_SUGGESTIONS: &[&str] = &[
    "/loot ",
    "/loot give @s ",
    "/loot give @s mine ~ ~ ~ ",
    "/loot replace entity @s ",
    "/loot replace entity @s hotbar.",
    "/loot replace block ~ ~ ~ con",
    "/loot spawn ~ ~ ~ m",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios((vanilla, None), (ours, None), "loot", &[(OPERATOR, loot)])
}

fn loot(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    run(session, SETUP);
    for command in LOOT_COMMANDS {
        match SLOT_FILLERS.contains(command) {
            true => give(session, command),
            false => session.answered(&format!("/{command}"), &[play::chat_command(command)]),
        }
    }
    let spawn = "loot spawn ~ ~ ~ mine ~ ~-1 ~";
    session.awaiting(
        &format!("/{spawn}"),
        &[play::chat_command(spawn)],
        picks_up,
        STEP,
    );
    suggest(session, LOOT_SUGGESTIONS);
}

pub fn give(session: &mut Session, command: &str) {
    session.awaiting(
        &format!("/{command}"),
        &[play::chat_command(command)],
        sets_slot,
        STEP,
    );
}

pub fn run_giving(session: &mut Session, commands: &[&str], gives: &[&str]) {
    for command in commands {
        match gives.contains(command) {
            true => give(session, command),
            false => run_reloading(session, &[command]),
        }
    }
}

fn sets_slot(entry: &str) -> bool {
    entry.starts_with(&hex(&[play_out::CONTAINER_SET_SLOT as u8]))
}
