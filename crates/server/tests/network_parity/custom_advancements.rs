use std::path::Path;
use std::time::Duration;

use calcite_protocol::play;

use super::commands::{run, suggest};
use super::datapacks::{add_later, remove_file, run_reloading};
use super::join::Session;
use super::pair::Pair;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

const GROUP: &str = "custom-advancements";
const LOCATION_CHECK: Duration = Duration::from_millis(1500);
const LEVITATING: Duration = Duration::from_millis(1500);
const SPREADING: Duration = Duration::from_secs(2);
const LOADING: Duration = Duration::from_secs(1);
const BROKEN_FILES: [&str; 47] = [
    "broken/data/broken/advancement/old_condition.json",
    "broken/data/broken/advancement/old_type.json",
    "broken/data/broken/advancement/bare_player.json",
    "broken/data/broken/advancement/listed_player.json",
    "broken/data/broken/advancement/no_conditions.json",
    "broken/data/broken/advancement/scalar_conditions.json",
    "broken/data/broken/advancement/spear_zero.json",
    "broken/data/broken/advancement/swapped_levels.json",
    "broken/data/broken/advancement/bad_effect.json",
    "broken/data/broken/advancement/single_reward_recipe.json",
    "broken/data/broken/advancement/numeric_loot.json",
    "broken/data/broken/advancement/bad_frame.json",
    "broken/data/broken/advancement/bad_icon.json",
    "broken/data/broken/advancement/air_icon.json",
    "broken/data/broken/advancement/bad_background.json",
    "broken/data/broken/advancement/bad_title.json",
    "broken/data/broken/advancement/bad_telemetry.json",
    "broken/data/broken/advancement/bad_parent.json",
    "broken/data/broken/advancement/bad_potion.json",
    "broken/data/broken/advancement/bad_slots.json",
    "broken/data/broken/advancement/bad_item.json",
    "broken/data/broken/advancement/bad_ingredients.json",
    "broken/data/broken/advancement/bad_signal.json",
    "broken/data/broken/advancement/bad_distance.json",
    "broken/data/broken/advancement/bad_requirement.json",
    "broken/data/broken/advancement/listed_criteria.json",
    "broken/data/broken/advancement/bad_inline_recipe.json",
    "broken/data/broken/advancement/bad_tag_list.json",
    "broken/data/broken/advancement/bad_block.json",
    "broken/data/broken/advancement/bad_dimension.json",
    "broken/data/broken/advancement/bad_function.json",
    "broken/data/broken/advancement/bad_experience.json",
    "broken/data/broken/advancement/bad_victims.json",
    "broken/data/broken/advancement/bad_unique.json",
    "broken/data/broken/advancement/bad_weapon.json",
    "broken/data/broken/advancement/bad_villager.json",
    "broken/data/broken/advancement/bad_fall.json",
    "broken/data/broken/advancement/bad_using.json",
    "broken/data/broken/advancement/bad_damage_tag.json",
    "broken/data/broken/advancement/syntax.json",
    "broken/data/broken/advancement/unknown.json",
    "broken/data/broken/advancement/requirements.json",
    "broken/data/broken/advancement/background.json",
    "broken/data/broken/advancement/empty.json",
    "broken/data/broken/advancement/unbound.json",
    "broken/data/broken/advancement/fields.json",
    "broken/data/broken/advancement/missing_tag.json",
];

const SETUP: &[&str] = &[
    "gamerule random_tick_speed 0",
    "clear",
    "recipe take @s *",
    "advancement revoke @s everything",
];

const EARNING: &[&str] = &[
    "give @s diamond",
    "give @s dirt",
    "recipe give @s minecraft:stick",
    "advancement grant @s only custom:secret",
    "advancement revoke @s only custom:diamonds",
    "advancement grant @s only custom:diamonds emerald",
    "advancement grant @s only custom:diamonds diamond",
    "give @s gravel",
    "give @s emerald",
    "advancement grant @s only custom:rewarded",
    "advancement grant @s only custom:looted inline",
];

const LISTED: &[&str] = &[
    "recipe give @s minecraft:torch",
    "recipe give @s minecraft:lever",
    "advancement grant @s only custom:listed looted",
    "advancement grant @s only custom:tag_rewarded",
    "clear @s",
];

const NEAR_CATALYST: &[&str] = &["gamerule mob_drops false", "setblock ~ ~ ~3 sculk_catalyst"];
const FLOATING_PIG: &str = "summon pig ~ ~5 ~1 {NoAI:1b,NoGravity:1b,Silent:1b}";
const PUNCH: &str = "damage @e[type=pig,limit=1] 1 minecraft:player_attack by @s";
const MAGIC: &str = "damage @e[type=pig,limit=1] 20 minecraft:magic";
const ATTACK: &str = "damage @e[type=pig,limit=1] 20 minecraft:player_attack by @s";
const KILL: &str = "kill @e[type=pig]";
const BLOOMING: Duration = Duration::from_secs(3);
const CLEARED: &[&str] = &[
    "setblock ~ ~ ~3 air",
    "kill @e[type=experience_orb]",
    "gamerule mob_drops true",
];
const FAR_CHUNK: &[&str] = &["forceload add 404 412"];

const CATALYST: &[&str] = &[
    "gamerule mob_drops false",
    "setblock 404 -60 412 sculk_catalyst",
    "summon pig 404 -55 410 {NoAI:1b,NoGravity:1b,Silent:1b,Tags:[\"marked\"]}",
    "damage @e[type=pig,tag=marked,limit=1] 20 minecraft:player_attack by @s",
];

const CATALYST_CLEANUP: &[&str] = &[
    "setblock 404 -60 412 air",
    "forceload remove 404 412",
    "gamerule mob_drops true",
];

const UNLOADING_ANSWERS: usize = 5;
const ANSWERED: &[&str] = &["list"];
const GRANTING: &[&str] = &["advancement grant @s through custom:root"];

const EFFECTS: &[&str] = &[
    "effect give @s minecraft:speed 10 1",
    "effect give @s minecraft:levitation 1",
];

const SUGGESTIONS: &[&str] = &[
    "/advancement grant @s only custom:",
    "/advancement grant @s only custom:diamonds ",
];

const BROKEN_COMMANDS: &[&str] = &[
    "reload",
    "advancement grant @s only custom:root",
    "advancement grant @s only broken:unknown",
];

const FIXED_COMMANDS: &[&str] = &[
    "reload",
    "advancement revoke @s everything",
    "advancement grant @s only orphan:lost",
    "datapack disable \"file/custom\"",
    "advancement grant @s only minecraft:story/mine_stone",
    "advancement grant @s only custom:root",
    "datapack enable \"file/custom\"",
    "advancement revoke @s everything",
];

pub fn compare(pair: &mut Pair) -> Vec<String> {
    let (vanilla, ours) = pair.addresses();
    let dirs = [pair.vanilla.dir.clone(), pair.ours.dir.clone()];
    let servers: [&Path; 2] = [dirs[0].as_path(), dirs[1].as_path()];
    let mut failures = compare_scenarios(
        (vanilla, None),
        (ours, None),
        "custom advancements",
        &[(OPERATOR, started)],
    );
    for _ in 0..UNLOADING_ANSWERS {
        pair.run_console_answered(ANSWERED);
    }
    add_later(GROUP, "broken", servers);
    add_later(GROUP, "orphan", servers);
    failures.extend(compare_scenarios(
        (vanilla, None),
        (ours, None),
        "broken advancements",
        &[(OPERATOR, broken)],
    ));
    for file in BROKEN_FILES {
        remove_file(servers, file);
    }
    failures.extend(compare_scenarios(
        (vanilla, None),
        (ours, None),
        "fixed advancements",
        &[(OPERATOR, fixed)],
    ));
    failures
}

fn started(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    run(session, SETUP);
    run(session, EARNING);
    run(session, FAR_CHUNK);
    session.step("waits for the far chunk to load", &[], LOADING);
    run(session, CATALYST);
    session.listen(
        "a marked pig the operator kills near a catalyst earns only the matching advancement",
        SPREADING,
    );
    run(session, CATALYST_CLEANUP);
    run(session, EFFECTS);
    session.step(
        "levitates until the effect ends",
        &[play::client_tick_end()],
        LEVITATING,
    );
    run(session, &["effect clear @s"]);
    run(session, LISTED);
    run(session, NEAR_CATALYST);
    run(session, &[FLOATING_PIG, KILL]);
    session.listen(
        "a pig nobody hurt earns nothing near the catalyst",
        BLOOMING,
    );
    run(session, &[FLOATING_PIG, PUNCH, MAGIC]);
    session.listen(
        "a punched pig that magic kills counts the punch as its killing blow",
        BLOOMING,
    );
    run(session, &[FLOATING_PIG, ATTACK]);
    session.listen(
        "a pig killed by its first hit has no earlier blow, so a player attack stands in",
        BLOOMING,
    );
    run(session, CLEARED);
    session.listen("the catalyst is gone", BLOOMING);
    run(session, GRANTING);
    suggest(session, SUGGESTIONS);
    run_reloading(session, &["reload"]);
}

fn broken(session: &mut Session) {
    run_reloading(session, BROKEN_COMMANDS);
}

fn fixed(session: &mut Session) {
    run_reloading(session, FIXED_COMMANDS);
    session.step(
        "waits for a location check",
        &[play::client_tick_end()],
        LOCATION_CHECK,
    );
}
