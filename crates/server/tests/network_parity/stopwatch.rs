pub const STOPWATCH_COMMANDS: &[&str] = &[
    "stopwatch create minecraft:race",
    "stopwatch create race",
    "stopwatch create Bad",
    "stopwatch query nothing",
    "stopwatch query nothing 2",
    "stopwatch restart nothing",
    "stopwatch remove nothing",
    "stopwatch restart race",
    "stopwatch create lap",
];

pub const STOPWATCH_SUGGESTIONS: &[&str] = &[
    "stopwatch query ",
    "stopwatch remove l",
    "stopwatch restart minecraft:",
];

pub const STOPWATCH_CLEANUP: &[&str] = &["stopwatch remove race", "stopwatch remove minecraft:lap"];
