use std::path::Path;

use super::commands::suggest;
use super::datapacks::{add_later, link_later, run_reloading, write_file};
use super::join::Session;
use super::pair::Pair;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

pub const GROUP: &str = "tags";
pub const FILES: &[(&str, &str)] = &[(
    "allowed_symlinks.txt",
    "# the packs the scene links into the world\n\n[regex].*/datapacks/tags/later/linkedpack\n[glob]**/tags/later/{late,l[a-b]te}.zip\n",
)];
const LINKS: [(&str, &str); 4] = [
    ("linkedpack", "linked"),
    ("late.zip", "linkedzip.zip"),
    ("filtered", "forbidden"),
    ("linkedpack", "haslink/data/inner"),
];
const LATER_PACKS: [&str; 9] = [
    "moretags",
    "late.zip",
    "filtered",
    "badfilter",
    "badjson",
    "nullmeta",
    "listmeta",
    "emptymeta",
    "haslink",
];

const CHANGED_FILES: [(&str, &str); 4] = [
    (
        "tagtest/data/tagtest/tags/block/stones.json",
        "{\"values\": [\"minecraft:dirt\"]}\n",
    ),
    (
        "tagtest/data/tagtest/tags/block/late_blocks.json",
        "{\"values\": [\"minecraft:stone\"]}\n",
    ),
    (
        "tagtest/data/tagtest/tags/block/unreadable.json",
        "{\"values\": 5}\n",
    ),
    (
        "tagtest/data/tagtest/tags/block/malformed.json",
        "{\"values\": [\"minecraft:dirt\",]}\n",
    ),
];

const START_COMMANDS: &[&str] = &[
    "forceload add -32 -32 31 31",
    "setblock 5 -62 5 stone",
    "execute if block 5 -62 5 #tagtest:stones",
    "execute if block 5 -62 5 #minecraft:wool",
    "execute if block 5 -62 5 #tagtest:nested",
    "execute if block 5 -62 5 #tagtest:broken",
    "execute if block 5 -62 5 #minecraft:logs",
    "execute if block 6 -62 6 #minecraft:wool",
    "setblock 9 -60 8 oak_fence",
    "setblock 8 -60 8 torch",
    "execute if block 9 -60 8 oak_fence[west=true]",
    "setblock 12 -60 8 oak_fence",
    "setblock 11 -60 8 glass",
    "execute if block 12 -60 8 oak_fence[west=true]",
    "give @s emerald 3",
    "give @s oak_planks 2",
    "give @s diamond",
    "clear @s #tagtest:gems 0",
    "clear @s #minecraft:planks 0",
    "clear @s #tagtest:missing 0",
    "execute if entity @s[type=#tagtest:people]",
    "execute if entity @s[type=#tagtest:nobody]",
    "execute if entity @s[type=!#tagtest:nobody]",
    "execute if entity @s[type=#tagtest:unknown]",
    "give @s diamond_pickaxe[can_break={blocks:\"#tagtest:stones\"}]",
    "give @s diamond_pickaxe[can_break={blocks:\"#tagtest:late_blocks\"}]",
    "function tagtest:uses",
    "function tagtest:check",
    "datapack list",
    "function zipped:hello",
    "function zipped:which",
    "function zipped:extra",
    "function nometa:hello",
    "function wide:hello",
    "function wide:packed",
    "execute if block 5 -62 5 #zipped:zipped_blocks",
];

const START_SUGGESTIONS: &[&str] = &[
    "/execute if block 5 -62 5 #tagtest:",
    "/execute if block 5 -62 5 #minecraft:wo",
    "/execute if block 5 -62 5 #minecraft:wool[",
    "/clear @s #tagtest:",
    "/execute if entity @s[type=#tagtest:",
];

const RELOADED_COMMANDS: &[&str] = &[
    "reload",
    "execute if block 5 -62 5 #tagtest:stones",
    "execute if block 6 -62 6 #tagtest:stones",
    "execute if block 5 -62 5 #tagtest:late_blocks",
    "execute if block 5 -62 5 #minecraft:wool",
    "execute if block 6 -62 6 #minecraft:wool",
    "function tagtest:uses",
    "function tagtest:check",
    "give @s diamond_pickaxe[can_break={blocks:\"#tagtest:late_blocks\"}]",
    "datapack disable \"file/tagtest\"",
    "execute if block 5 -62 5 #tagtest:stones",
    "execute if block 5 -62 5 #minecraft:wool",
    "execute if block 6 -62 6 #minecraft:wool",
    "clear @s #minecraft:planks 0",
    "execute if entity @s[type=#tagtest:people]",
    "datapack enable \"file/tagtest\"",
    "execute if block 5 -62 5 #minecraft:wool",
    "clear @s #tagtest:gems 0",
    "datapack list",
    "function latezip:hello",
    "clear @s #latezip:shiny 0",
    "datapack disable \"file/zipped.zip\"",
    "function zipped:hello",
    "execute if block 5 -62 5 #zipped:zipped_blocks",
    "datapack enable \"file/zipped.zip\" first",
    "function zipped:which",
    "function zipped:extra",
    "function zipped:hello",
    "execute if entity @s[type=#tagtest:people]",
    "execute if entity @s[type=#tagtest:nobody]",
    "function linked:hello",
    "datapack list",
];

const RELOADED_SUGGESTIONS: &[&str] = &[
    "/execute if block 5 -62 5 #tagtest:",
    "/execute if block 5 -62 5 #moretags:",
];

pub fn compare(pair: &mut Pair) -> Vec<String> {
    let (vanilla, ours) = pair.addresses();
    let dirs = [pair.vanilla.dir.clone(), pair.ours.dir.clone()];
    let servers: [&Path; 2] = [dirs[0].as_path(), dirs[1].as_path()];
    let mut failures = compare_scenarios(
        (vanilla, None),
        (ours, None),
        "tags",
        &[(OPERATOR, started)],
    );
    for pack in LATER_PACKS {
        add_later(GROUP, pack, servers);
    }
    for (pack, link) in LINKS {
        link_later(GROUP, pack, link, servers);
    }
    for (path, text) in CHANGED_FILES {
        write_file(servers, path, text);
    }
    failures.extend(compare_scenarios(
        (vanilla, None),
        (ours, None),
        "reloaded tags",
        &[(OPERATOR, reloaded)],
    ));
    failures
}

fn started(session: &mut Session) {
    run_reloading(session, START_COMMANDS);
    suggest(session, START_SUGGESTIONS);
}

fn reloaded(session: &mut Session) {
    run_reloading(session, RELOADED_COMMANDS);
    suggest(session, RELOADED_SUGGESTIONS);
}
