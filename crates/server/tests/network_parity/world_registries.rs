use super::commands::run;
use super::join::Session;
use calcite_protocol::configuration;

use super::login::{self, Scenario, Send, hello};
use super::pair::Pair;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

const JOINER: &str = "Registrar";

const DAMAGE_COMMANDS: &[&str] = &[
    "gamemode survival",
    "effect give @s saturation 60 255 true",
    "effect clear @s saturation",
    "damage @s 2 regtest:zap",
    "damage @s 1 minecraft:cactus",
    "damage @s 1 regtest:aaa_first",
    "damage @s 1 minecraft:generic",
    "damage @s 1 minecraft:in_fire",
    "damage @s 1 minecraft:fall",
    "execute if entity @s[nbt={foodSaturationLevel:20.0f}]",
    "kill @s",
];

pub fn compare(pair: &mut Pair) -> Vec<String> {
    let (vanilla, ours) = pair.addresses();
    let declined = configuration::select_known_packs_reply(&[]).expect("short");
    let scenarios = [
        Scenario {
            reaches_registries: true,
            ..Scenario::new("custom registry entries", vec![hello(JOINER)])
        },
        Scenario {
            reply_packs: false,
            reaches_registries: true,
            configuration: vec![Send::Packet(declined)],
            ..Scenario::new("client without the known packs", vec![hello(JOINER)])
        },
    ];
    let mut failures = login::compare_scenarios(&scenarios, (vanilla, None), (ours, None));
    failures.extend(compare_scenarios(
        (vanilla, None),
        (ours, None),
        "world registries",
        &[(OPERATOR, damaged)],
    ));
    failures
}

fn damaged(session: &mut Session) {
    run(session, DAMAGE_COMMANDS);
}
