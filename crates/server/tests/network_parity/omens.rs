use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play;

use super::commands::run;
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;
use super::spawned::type_id;

const SETTLE: Duration = Duration::from_millis(1500);
const CLAIM: Duration = Duration::from_millis(4000);
const ARENA: &[&str] = &[
    "gamerule random_tick_speed 0",
    "difficulty normal",
    "gamemode creative",
    "effect give @s minecraft:saturation 1 20 true",
    "time set 1000",
    "gamerule advance_time false",
    "tp @s 0.5 -60 0.5 -90 0",
    "fill 2 -61 -2 6 -57 2 minecraft:glass hollow",
    "setblock 3 -60 0 minecraft:red_bed[part=foot,facing=east]",
];
const VILLAGER: &str = "minecraft:villager";
const SETTLER: &[&str] =
    &[r#"summon villager 5.5 -60 0.5 {Silent:1b,UUID:[I;7,7,6,1],Tags:["settler"]}"#];
const HEAD: &str = "setblock 4 -60 0 minecraft:red_bed[part=head,facing=east]";
const SETTLED: &[&str] = &[
    "data merge entity @e[tag=settler,limit=1] {NoAI:1b}",
    r#"execute if entity @e[tag=settler,nbt={Brain:{memories:{"minecraft:home":{}}}}]"#,
];
const STRONGER: &[&str] = &[
    "effect give @s minecraft:raid_omen 100 4",
    "effect give @s minecraft:bad_omen 30 0",
];
const TURNED: &[&str] = &[
    "data get entity @s raid_omen_position",
    r#"execute unless entity @s[nbt={active_effects:[{id:"minecraft:bad_omen"}]}]"#,
    "effect clear @s minecraft:raid_omen",
    "data get entity @s raid_omen_position",
    "effect clear @s",
];
const SPECTATING: &[&str] = &[
    "gamemode spectator",
    "effect give @s minecraft:bad_omen 30 1",
];
const PEACEFUL: &[&str] = &[
    "gamemode creative",
    "difficulty peaceful",
    "effect give @s minecraft:bad_omen 30 2",
];
const AWAY: &[&str] = &[
    "difficulty normal",
    "tp @s 60.5 -60 60.5",
    "effect give @s minecraft:bad_omen 30 3",
];
const KEPT: &[&str] = &[
    r#"execute if entity @s[nbt={active_effects:[{id:"minecraft:bad_omen"}]}]"#,
    "data get entity @s raid_omen_position",
    "effect clear @s",
];

const GONE: &[&str] = &["tp @e[tag=settler] 5.5 -60 0.5", "kill @e[type=villager]"];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios((vanilla, None), (ours, None), "omens", &[(OPERATOR, omens)])
}

fn settle(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    session
        .transcript
        .hidden_mover_kinds
        .push(type_id(VILLAGER));
    run(session, ARENA);
    run(session, SETTLER);
    wait(session, "lets the villager settle", SETTLE);
    session.step(
        "finishes the bed for the villager to claim",
        &[play::chat_command(HEAD)],
        CLAIM,
    );
    run(session, SETTLED);
}

fn wait(session: &mut Session, label: &str, time: Duration) {
    session.step(label, &[play::client_tick_end()], time);
}

fn omens(session: &mut Session) {
    settle(session);
    run(session, STRONGER);
    wait(session, "turns the bad omen", SETTLE);
    run(session, TURNED);
    for (label, commands) in [
        ("keeps it as a spectator", SPECTATING),
        ("keeps it on peaceful", PEACEFUL),
        ("keeps it away from the village", AWAY),
    ] {
        run(session, commands);
        wait(session, label, SETTLE);
        run(session, KEPT);
    }
    run(session, GONE);
    wait(session, "lets the villager vanish", SETTLE);
}
