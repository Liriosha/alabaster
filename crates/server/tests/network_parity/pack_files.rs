use super::datapacks::run_reloading;
use super::join::Session;
use super::pair::Pair;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

const COMMANDS: &[&str] = &[
    "datapack list",
    "function shared:kept",
    "function shared:hidden",
    "function shared:hidden_too",
    "function b_filter:hidden",
    "function shared:things",
    "function #shared:things",
    "function #shared:others",
    "loot give @s loot minecraft:blocks/dirt",
    "function trailing:hello",
    "function zip64:hello",
    "function #badtags:fine",
    "function #badtags:trailing",
    "function #badtags:unterminated_string",
    "function #badtags:unterminated_object",
    "function #badtags:array_root",
    "function #badtags:empty",
    "reload",
    "function shared:hidden",
    "function #shared:others",
    "function zip64:hello",
];

pub fn compare(pair: &mut Pair) -> Vec<String> {
    let (vanilla, ours) = pair.addresses();
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "pack files",
        &[(OPERATOR, files)],
    )
}

fn files(session: &mut Session) {
    run_reloading(session, COMMANDS);
}
