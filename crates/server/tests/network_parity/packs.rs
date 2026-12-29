use std::fs;
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

use super::commands::suggest;
use super::datapacks::{add_later, remove_file, run_reloading, write_file};
use super::join::Session;
use super::pair::Pair;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

const GROUP: &str = "datapacks";
const LATER_PACKS: [&str; 4] = ["late", "broken_meta", "mismatched", "bad_overlay"];
const CREATED: [&str; 2] = [
    "world/datapacks/newpack/pack.mcmeta",
    "world/datapacks/styled/pack.mcmeta",
];
const CREATE_LIMIT: Duration = Duration::from_secs(20);
const POLL: Duration = Duration::from_millis(100);
const SETTLE: Duration = Duration::from_millis(500);

const LIST_COMMANDS: &[&str] = &[
    "datapack list",
    "datapack list enabled",
    "datapack list available",
    "function pack:hello",
    "function over:which",
    "function over:extra",
    "datapack enable \"file/dormant\"",
    "function pack:hello",
    "datapack enable \"file/dormant\"",
    "datapack disable \"file/dormant\"",
    "datapack disable \"file/dormant\"",
    "datapack enable \"file/dormant\" first",
    "datapack list enabled",
    "function pack:hello",
    "datapack disable \"file/dormant\"",
    "datapack enable \"file/dormant\" last",
    "datapack disable \"file/dormant\"",
    "datapack enable \"file/dormant\" before vanilla",
    "datapack disable \"file/dormant\"",
    "datapack enable \"file/dormant\" after \"file/parity\"",
    "datapack list enabled",
    "datapack disable \"file/dormant\"",
    "datapack enable \"file/dormant\" before \"file/missing\"",
    "datapack enable \"file/dormant\" after \"file/dormant\"",
    "datapack enable \"file/dormant\" before minecart_improvements",
    "datapack enable \"file/experimental\"",
    "datapack enable minecart_improvements",
    "datapack disable minecart_improvements",
    "datapack enable vanilla",
    "datapack enable nothing",
    "datapack disable \"file/nothing\"",
    "datapack enable file/old",
    "datapack disable \"file/old\"",
    "datapack create made \"by an operator\"",
    "datapack",
    "datapack list everything",
];

const LIST_SUGGESTIONS: &[&str] = &[
    "datapack ",
    "datapack enable ",
    "datapack enable \"file/d",
    "datapack disable ",
    "datapack disable \"",
    "datapack enable \"file/dormant\" after ",
    "datapack list ",
];

const LATE_COMMANDS: &[&str] = &[
    "datapack list available",
    "reload",
    "datapack list enabled",
    "function late:fine",
    "function late:broken",
    "function late:owner_only",
    "function #late:missing",
    "function #late:chain",
    "function #late:cycle_a",
    "function #late:no_values",
    "function over:which",
];

const UPPER_COMMANDS: &[&str] = &[
    "reload",
    "function late:fine",
    "datapack disable \"file/late\"",
    "function late:fine",
];

pub const CONSOLE: &[&str] = &[
    "datapack create newpack \"A new pack\"",
    "datapack create newpack \"Again\"",
    "datapack create Bad \"x\"",
    "datapack create con \"x\"",
    "datapack create com7.txt \"x\"",
    "datapack create . \"x\"",
    "datapack create .. \"x\"",
    "datapack create \"\" \"x\"",
    "datapack create styled {\"text\":\"Styled\",\"color\":\"red\",\"bold\":true}",
    "datapack list available",
    "datapack enable \"file/newpack\"",
    "datapack list enabled",
];

pub fn compare(pair: &mut Pair) -> Vec<String> {
    let (vanilla, ours) = pair.addresses();
    let dirs = [pair.vanilla.dir.clone(), pair.ours.dir.clone()];
    let servers = [dirs[0].as_path(), dirs[1].as_path()];
    let mut failures = compare_scenarios(
        (vanilla, None),
        (ours, None),
        "datapacks",
        &[(OPERATOR, listing)],
    );
    for pack in LATER_PACKS {
        add_later(GROUP, pack, servers);
    }
    failures.extend(compare_scenarios(
        (vanilla, None),
        (ours, None),
        "late packs",
        &[(OPERATOR, late)],
    ));
    remove_file(servers, "late/data/late/tags/function/no_values.json");
    write_file(
        servers,
        "late/data/late/function/Upper.mcfunction",
        "say upper\n",
    );
    failures.extend(compare_scenarios(
        (vanilla, None),
        (ours, None),
        "invalid paths",
        &[(OPERATOR, upper)],
    ));
    pair.run_console(CONSOLE);
    failures.extend(compare_created(servers));
    failures
}

fn listing(session: &mut Session) {
    run_reloading(session, LIST_COMMANDS);
    suggest(session, LIST_SUGGESTIONS);
}

fn late(session: &mut Session) {
    run_reloading(session, LATE_COMMANDS);
}

fn upper(session: &mut Session) {
    run_reloading(session, UPPER_COMMANDS);
}

fn compare_created(servers: [&Path; 2]) -> Vec<String> {
    let started = Instant::now();
    while !CREATED
        .iter()
        .all(|file| servers.iter().all(|server| server.join(file).is_file()))
    {
        if started.elapsed() > CREATE_LIMIT {
            return vec!["datapack create wrote no pack.mcmeta in time".to_owned()];
        }
        thread::sleep(POLL);
    }
    thread::sleep(SETTLE);
    CREATED
        .iter()
        .filter_map(|file| {
            let [vanilla, ours] =
                servers.map(|server| fs::read_to_string(server.join(file)).unwrap_or_default());
            (vanilla != ours)
                .then(|| format!("{file} differs\n  vanilla:\n{vanilla}\n  ours:\n{ours}"))
        })
        .collect()
}
