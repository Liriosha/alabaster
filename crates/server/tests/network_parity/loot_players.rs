use std::path::Path;

use super::datapacks::{add_later, run_reloading};
use super::join::Session;
use super::pair::Pair;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

const GROUP: &str = "loot-players";
const PLAYER: &[&str] = &[
    "execute if predicate players:anything",
    "execute if predicate players:leveled",
    "xp set @s 6 levels",
    "execute if predicate players:leveled",
    "execute if predicate players:fed",
    "execute if predicate players:hungry",
    "execute if predicate players:survivor",
    "execute if predicate players:creative",
    "gamemode creative",
    "execute if predicate players:creative",
    "gamemode survival",
    "execute if predicate players:jumper",
    "execute if predicate players:dirt_miner",
    "execute if predicate players:knows_planks",
    "recipe give @s minecraft:oak_planks",
    "execute if predicate players:knows_planks",
    "recipe take @s *",
    "execute if predicate players:rooted",
    "execute if predicate players:unrooted",
    "execute if predicate players:criteria",
    "execute if predicate players:criteria_done",
    "execute if predicate players:missing_advancement",
    "execute if predicate players:still",
    "execute if predicate players:empty_head",
    "execute if predicate players:held_diamond",
    "item replace entity @s weapon.mainhand with diamond",
    "item replace entity @s armor.head with diamond_helmet",
    "execute if predicate players:held_diamond",
    "execute if predicate players:empty_head",
];
const RIDING: &[&str] = &[
    "execute if predicate players:carted",
    "summon minecart ~ ~ ~ {NoGravity:1b,Tags:[\"cart\"],UUID:[I;5,6,7,8]}",
    "ride @s mount @e[type=minecart,limit=1]",
    "execute if predicate players:carted",
    "execute if predicate players:rooted_nbt",
    "ride @s dismount",
    "kill @e[type=minecart]",
];
const LOOKING_SUMMON: &[&str] = &[
    "forceload add 0 0",
    "tp @s ~ ~ ~ 0 0",
    "execute if predicate players:looking_pig",
    "summon pig ~ ~1 ~3 {NoAI:1b,NoGravity:1b,Silent:1b,Tags:[\"seen\"],DeathLootTable:\"minecraft:empty\",UUID:[I;9,10,11,12]}",
];
const LOOKING: &[&str] = &[
    "tp @s ~ ~ ~ 0 0",
    "execute if predicate players:looking_pig",
    "execute if predicate players:looking_near",
    "execute if predicate players:looking_tagged",
];
const LOOKING_BLOCKED: &[&str] = &[
    "tp @s ~ ~ ~ 0 0",
    "setblock ~ ~1 ~1 glass",
    "execute if predicate players:looking_pig",
    "setblock ~ ~1 ~1 air",
    "execute if predicate players:looking_pig",
    "tp @s ~ ~ ~ 180 0",
    "execute if predicate players:looking_pig",
];
const LOOKING_KILL: &[&str] = &["kill @e[type=pig]"];
const LIGHTNING: &[&str] = &[
    "forceload add 30 30",
    "function players:strike",
    "execute if predicate players:bolt",
    "function players:strike_pig",
];
const BROKEN: &[&str] = &["reload", "execute if predicate players:anything"];

pub fn compare(pair: &mut Pair) -> Vec<String> {
    let (vanilla, ours) = pair.addresses();
    let dirs = [pair.vanilla.dir.clone(), pair.ours.dir.clone()];
    let servers: [&Path; 2] = [dirs[0].as_path(), dirs[1].as_path()];
    let mut failures = compare_scenarios(
        (vanilla, None),
        (ours, None),
        "player predicates",
        &[(OPERATOR, |session: &mut Session| {
            run_reloading(session, PLAYER)
        })],
    );
    failures.extend(compare_scenarios(
        (vanilla, None),
        (ours, None),
        "riding predicates",
        &[(OPERATOR, |session: &mut Session| {
            run_reloading(session, RIDING)
        })],
    ));
    failures.extend(compare_scenarios(
        (vanilla, None),
        (ours, None),
        "looking summon",
        &[(OPERATOR, |session: &mut Session| {
            run_reloading(session, LOOKING_SUMMON)
        })],
    ));
    failures.extend(compare_scenarios(
        (vanilla, None),
        (ours, None),
        "looking predicates",
        &[(OPERATOR, |session: &mut Session| {
            run_reloading(session, LOOKING)
        })],
    ));
    failures.extend(compare_scenarios(
        (vanilla, None),
        (ours, None),
        "looking blocked",
        &[(OPERATOR, |session: &mut Session| {
            run_reloading(session, LOOKING_BLOCKED)
        })],
    ));
    failures.extend(compare_scenarios(
        (vanilla, None),
        (ours, None),
        "looking kill",
        &[(OPERATOR, |session: &mut Session| {
            run_reloading(session, LOOKING_KILL)
        })],
    ));
    failures.extend(compare_scenarios(
        (vanilla, None),
        (ours, None),
        "lightning predicates",
        &[(OPERATOR, |session: &mut Session| {
            run_reloading(session, LIGHTNING)
        })],
    ));
    add_later(GROUP, "broken", servers);
    failures.extend(compare_scenarios(
        (vanilla, None),
        (ours, None),
        "broken player predicates",
        &[(OPERATOR, |session: &mut Session| {
            run_reloading(session, BROKEN)
        })],
    ));
    failures
}
