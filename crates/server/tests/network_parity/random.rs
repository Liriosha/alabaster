pub const RANDOM_COMMANDS: &[&str] = &[
    "random value 1..6 minecraft:test",
    "random value 1..6 test",
    "random roll 1..100 minecraft:dice",
    "random value 0..2147483646 minecraft:wide",
    "random value 5..5",
    "random value 1.. minecraft:open",
    "random value ..0",
    "random value -2147483648..-1",
    "random value 6..1",
    "random value abc",
    "random value 1..6 Bad",
    "random reset minecraft:test",
    "random value 1..6 minecraft:test",
    "random reset minecraft:test 42 false true",
    "random value 1..6 minecraft:test",
    "random reset * 7 true false",
    "random value 1..6 minecraft:other",
    "random reset *",
    "random value 1..6 minecraft:dice",
    "random value 1..6 minecraft:coin",
];

pub const RANDOM_SUGGESTIONS: &[&str] = &[
    "random value 1..6 ",
    "random roll 1..6 minecraft:c",
    "random reset ",
];
