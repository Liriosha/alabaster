use calcite_nbt::{Accounter, Tag, read_any, write_any};

use super::normalize::hex;

const TIMED_MESSAGES: [&str; 4] = [
    "commands.tick.query.rate.running",
    "commands.tick.query.rate.sprinting",
    "commands.tick.query.percentiles",
    "commands.tick.sprint.report",
];
const MASKED: &str = "masked";
pub const TIMINGS_MASKED: &str = "system_chat timings masked";

pub const TICK_COMMANDS: &[&str] = &[
    "tick query",
    "tick rate 0.5",
    "tick rate 10001",
    "tick rate 25.25",
    "tick query",
    "tick rate 20",
    "tick step",
    "tick step stop",
    "tick sprint stop",
    "tick freeze",
    "tick query",
    "tick freeze",
    "tick step 1d",
    "tick step 0",
    "tick step stop",
    "tick step stop",
    "tick step",
    "tick step 1d",
    "tick freeze",
    "tick unfreeze",
    "tick sprint 3",
    "tick sprint stop",
    "tick query",
];

pub const TICK_SUGGESTIONS: &[&str] = &[
    "tick ",
    "tick rate ",
    "tick step ",
    "tick sprint ",
    "tick sprint 1",
];

pub fn masked_timings(chat: &[u8]) -> Option<String> {
    let mut tag = read_any(chat, &mut Accounter::unlimited()).ok()??;
    if !mask(&mut tag) {
        return None;
    }
    let mut encoded = Vec::new();
    write_any(Some(&tag), &mut encoded);
    Some(format!("{TIMINGS_MASKED} {}", hex(&encoded)))
}

fn mask(tag: &mut Tag) -> bool {
    match tag {
        Tag::Compound(compound) => {
            let timed = matches!(compound.get("translate"), Some(Tag::String(key)) if TIMED_MESSAGES.contains(&key.as_str()));
            let mut masked = false;
            if timed && let Some(Tag::List(args)) = compound.get_mut("with") {
                args.iter_mut()
                    .for_each(|arg| *arg = Tag::String(MASKED.to_owned()));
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
