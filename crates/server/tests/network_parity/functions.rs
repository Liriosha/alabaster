use std::net::SocketAddr;

use calcite_nbt::{Accounter, Tag, read_any, write_any};

use super::commands::{run, suggest};
use super::join::Session;
use super::normalize::hex;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

const SCHEDULED_MESSAGES: [&str; 4] = [
    "commands.schedule.created.function",
    "commands.schedule.created.tag",
    "commands.debug.function.success.single",
    "commands.debug.function.success.multiple",
];
const GAME_TIME_ARGUMENT: usize = 2;
const GAME_TIME_TEXT: &str = " at gametime ";
const MASKED: &str = "masked";

pub const FUNCTION_COMMANDS: &[&str] = &[
    "scoreboard objectives add calls dummy",
    "function test:hello",
    "function test:seven",
    "function test:fail",
    "function test:early",
    "function test:nested",
    "function test:forward",
    "function test:nothing",
    "function test:runner",
    "function test:continued",
    "function test:unknown",
    "function test:Bad",
    "function #test:group",
    "function #test:inner",
    "function #test:empty",
    "function #test:unknown",
    "function #test:optional",
    "function test:hello extra",
    "function",
];

pub const MACRO_COMMANDS: &[&str] = &[
    "function test:greet {greeting: \"Hello\", name: \"Operator\"}",
    "function test:greet {greeting: \"Hello\", name: \"Operator\"}",
    "function test:greet {name: \"Operator\", greeting: \"Hi\", extra: 1}",
    "function test:greet",
    "function test:greet {greeting: \"Hi\"}",
    "function test:greet {greeting: \"Hi\"",
    "data merge storage test:args {greeting: \"Hey\", name: \"Stored\", nested: {greeting: \"Inner\", name: \"Path\"}, number: 5, many: [{a: 1}, {a: 2}]}",
    "function test:greet with storage test:args",
    "function test:greet with storage test:args nested",
    "function test:greet with storage test:args number",
    "function test:greet with storage test:args missing",
    "function test:greet with storage test:args many[]",
    "function test:greet with storage test:empty",
    "function test:greet with entity @s",
    "function test:greet with entity @e[type=pig]",
    "setblock ~ ~ ~3 chest{components:{\"minecraft:custom_data\":{greeting:\"Yo\",name:\"Chest\"}}}",
    "function test:greet with block ~ ~ ~3 components.\"minecraft:custom_data\"",
    "function test:greet with block ~ ~ ~3",
    "function test:greet with block ~ ~ ~3 Items",
    "function test:greet with block ~ ~-1 ~",
    "function test:greet with block ~ ~ ~3000",
    "setblock ~ ~ ~3 air",
    "function test:numbers {int: 1, byte: 2b, short: 3s, long: 4L, float: 0.1f, double: 0.1d, tiny: 1.0e-20d, big: 1.5e20d, negative: -0.0d, string: \"text\", list: [1, 2], compound: {a: 1b}, bytes: [B; 1b, 2b]}",
    "function test:numbers {int: -1, byte: -2b, short: 0s, long: 9000000000L, float: 2.5f, double: 0.125d, tiny: 5.0e-16d, big: 123456789.123456789d, negative: -1.5f, string: \"a b\", list: [], compound: {}, bytes: [I; 1, 2]}",
    "function test:dynamic {command: \"say built by a macro\"}",
    "function test:dynamic {command: \"nonexistent command\"}",
    "function test:dynamic {command: \"say\"}",
    "function test:seven {ignored: 1}",
    "function test:accented {\"é_1\": \"accented\"}",
    "function test:superscript {\"x²\": 1}",
    "function test:astral {\"𝒜\": 1}",
    "data merge storage test:big {text: \"a\"}",
    "function test:grow_text",
    "function test:double with storage test:big",
    "schedule function test:overgrow 1t",
];

const DOUBLINGS: usize = 21;
const GROW: &str = "function test:grow with storage test:big";

const BAD_CRITERIA: &str = "scoreboard objectives add bad custom:Jump";

const OVERFLOW_COMMANDS: &[&str] = &[
    BAD_CRITERIA,
    "function test:criteria",
    "schedule function test:overflow 1t",
    "function test:digits {\"x²\": 1}",
    "data remove storage test:big v",
];

pub const RETURN_COMMANDS: &[&str] = &[
    "execute store result storage test:out stored int 1 run function test:seven",
    "execute store success storage test:out succeeded byte 1 run function test:fail",
    "execute store result storage test:out hello int 1 run function test:hello",
    "execute store result storage test:out group int 1 run function #test:group",
    "execute store result storage test:out empty int 1 run function #test:empty",
    "execute as @a run function test:hello",
    "execute if function test:seven run say if passed",
    "execute unless function test:seven run say unless passed",
    "execute if function test:fail run say fail passed",
    "execute unless function test:fail run say fail failed",
    "execute if function test:unknown run say unknown",
    "execute if function #test:empty run say empty",
    "execute if function test:greet run say macro",
    "execute if function #test:group run say group",
    "execute if function test:seven",
    "function test:conditions",
    "return 5",
    "return fail",
    "return run say returned",
    "return run function test:seven",
    "return run return 4",
    "execute store result storage test:out top int 1 run return 9",
    "execute store result storage test:out failed int 1 run return fail",
    "execute store result storage test:out ran int 1 run return run function test:seven",
    "return",
    "return nine",
    "gamerule max_command_sequence_length 50",
    "function test:loop",
    "scoreboard players get #depth calls",
    "gamerule max_command_sequence_length 3",
    "function test:nested",
    "gamerule max_command_sequence_length 65536",
    "data merge storage test:flags {tick: 1b}",
    "data get storage test:out",
];

pub const SCHEDULE_COMMANDS: &[&str] = &[
    "schedule function test:later 1t",
    "schedule function test:later 0t",
    "schedule function test:later 0.4",
    "schedule function test:greet 1t",
    "schedule function test:unknown 1t",
    "schedule function #test:optional 2t",
    "schedule function #test:nothing 3t",
    "schedule function test:later 100000t",
    "schedule function test:later 100000t append",
    "schedule function test:later 200000t replace",
    "schedule function test:hello 300000t",
    "schedule clear test:hello",
    "schedule clear test:hello",
    "schedule clear #test:optional",
    "schedule clear minecraft:nothing",
    "schedule function test:later 400000t append",
    "schedule function test:hello -1",
];

pub const PENDING_TAG_SCHEDULES: &[&str] = &[
    "schedule function #test:optional 1d",
    "schedule function #test:group 500000t",
];

pub const PENDING_SUGGESTIONS: &[&str] = &["schedule clear test:"];

pub const FUNCTION_SUGGESTIONS: &[&str] = &[
    "function ",
    "function test:",
    "function #",
    "function #test:g",
    "function te",
    "execute if function ",
    "schedule function t",
    "schedule clear ",
    "schedule clear test:l",
    "function test:greet with storage ",
];

pub const CONSOLE: &[&str] = &[
    "data remove storage test:big text",
    "function test:hello",
    "function test:seven",
    "function #test:group",
    "function test:missing",
    "execute store result storage test:console r int 1 run function test:seven",
    "schedule function test:later 1t",
    "schedule clear test:nothing",
    "return 1",
    "save-all",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "functions",
        &[(OPERATOR, functions)],
    )
}

fn functions(session: &mut Session) {
    run(session, FUNCTION_COMMANDS);
    run(session, MACRO_COMMANDS);
    run(session, RETURN_COMMANDS);
    run(session, SCHEDULE_COMMANDS);
    suggest(session, FUNCTION_SUGGESTIONS);
    run(session, PENDING_TAG_SCHEDULES);
    suggest(session, PENDING_SUGGESTIONS);
    suggest(
        session,
        &[
            "schedule clear ",
            "scoreboard objectives add bad custom:Jump ",
        ],
    );
    run(session, &["data modify storage test:big v set value \"a\""]);
    run(session, &[GROW; DOUBLINGS]);
    run(session, OVERFLOW_COMMANDS);
}

pub fn masked_schedule(chat: &[u8]) -> Option<String> {
    let mut tag = read_any(chat, &mut Accounter::unlimited()).ok()??;
    if !mask(&mut tag) {
        return None;
    }
    let mut encoded = Vec::new();
    write_any(Some(&tag), &mut encoded);
    Some(format!("system_chat game time masked {}", hex(&encoded)))
}

fn mask(tag: &mut Tag) -> bool {
    match tag {
        Tag::Compound(compound) => {
            let scheduled = matches!(compound.get("translate"), Some(Tag::String(key)) if SCHEDULED_MESSAGES.contains(&key.as_str()));
            let mut masked = false;
            if scheduled
                && let Some(Tag::List(args)) = compound.get_mut("with")
                && let Some(time) = args.get_mut(GAME_TIME_ARGUMENT)
            {
                *time = Tag::String(MASKED.to_owned());
                masked = true;
            }
            let keys: Vec<String> = compound.iter().map(|(key, _)| key.to_owned()).collect();
            for key in keys {
                if let Some(value) = compound.get_mut(&key) {
                    masked |= mask(value);
                }
            }
            masked
        }
        Tag::List(items) => items
            .iter_mut()
            .fold(false, |masked, item| mask(item) | masked),
        _ => false,
    }
}

pub fn masked_game_time(record: &str) -> String {
    let Some(start) = record.find(GAME_TIME_TEXT) else {
        return record.to_owned();
    };
    let digits = start + GAME_TIME_TEXT.len();
    let end = record[digits..]
        .find(|character: char| !character.is_ascii_digit())
        .map_or(record.len(), |offset| digits + offset);
    format!("{}{MASKED}{}", &record[..digits], &record[end..])
}
