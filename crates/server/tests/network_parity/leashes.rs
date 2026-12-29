use std::net::SocketAddr;
use std::time::Duration;

use calcite_data::Direction;
use calcite_protocol::play;

use super::commands::{self, step_ticks, step_ticks_at_once};
use super::interaction::{MAIN_HAND, Sequence};
use super::join::Session;
use super::players::{OPERATOR, uuid_array};
use super::scenario::compare_scattered_scenarios;
use super::sight::punch;
use super::spawned::type_id;

const SETTLE: Duration = Duration::from_millis(1500);
const PULL_TICKS: u64 = 3;
const DEATH_TICKS: u64 = 22;
const LOST_TICKS: u64 = 102;
const PIG: &str = "minecraft:pig";
const KNOT: &str = "minecraft:leash_knot";

const SETUP: &[&str] = &[
    "gamemode survival",
    "tp @s 0.5 -60 0.5 0 0",
    "give @s minecraft:lead 16",
    "fill -6 -60 -6 -6 -60 -4 minecraft:oak_fence",
    "tick freeze",
];
const PULLED: &str = r#"summon pig 3.5 -60 0.5 {NoAI:1b,Silent:1b,DeathLootTable:"minecraft:empty",Rotation:[90f,0f],Tags:["pulled"]}"#;
const PULLS: &[&str] = &[
    "tp @s 9.5 -60 0.5",
    "tp @s 11.5 -60 0.5",
    "tp @s 16.5 -60 0.5",
];
const TWISTED: &[&str] = &[
    "forceload add 192 0",
    r#"summon pig 200.5 -60 0.5 {NoAI:1b,Silent:1b,DeathLootTable:"minecraft:empty",Tags:["far"],UUID:[I;1,2,3,5]}"#,
    r#"summon pig 207.5 -60 5.5 {NoAI:1b,Silent:1b,DeathLootTable:"minecraft:empty",Tags:["far","twisted"],leash:{UUID:[I;1,2,3,5]}}"#,
];
const TWIST_TICKS: u64 = 8;
const VOICED: &str =
    r#"summon pig 0.5 -60 3.5 {NoAI:1b,DeathLootTable:"minecraft:empty",Tags:["voiced"]}"#;
const PARTNER: &str = r#"summon pig -3.5 -60 0.5 {NoAI:1b,Silent:1b,DeathLootTable:"minecraft:empty",Tags:["partner"]}"#;
const TETHERS: &[&str] = &[
    "gamerule entity_drops false",
    "tp @s 20.5 -60 4.5 0 0",
    "tick freeze",
    r#"summon pig 20.5 -60 10.5 {NoAI:1b,Silent:1b,DeathLootTable:"minecraft:empty",UUID:[I;1,2,3,9],Tags:["tether"]}"#,
    r#"summon bat 23.5 -59 10.5 {NoAI:1b,Silent:1b,NoGravity:1b,Tags:["tether","flier"],leash:{UUID:[I;1,2,3,9]}}"#,
    r#"summon pig 17.5 -60 10.5 {NoAI:1b,Silent:1b,DeathLootTable:"minecraft:empty",Tags:["tether","walker"],leash:{UUID:[I;1,2,3,9]}}"#,
];
const TETHER_TICKS: u64 = 3;
const TETHERED: &[&str] = &[
    "data get entity @e[tag=flier,limit=1] home_radius",
    "data get entity @e[tag=walker,limit=1] home_radius",
    "data get entity @e[tag=walker,limit=1] home_pos",
    "data merge entity @e[tag=walker,limit=1] {PersistenceRequired:1b}",
];
const RELINKED: &[&str] = &[
    "execute as @e[tag=walker] on leasher run data get entity @s UUID",
    "data get entity @e[tag=walker,limit=1] leash",
];
const SHEARS: &str = "item replace entity @s weapon.mainhand with minecraft:shears";
const LEADS: &str = "item replace entity @s weapon.mainhand with minecraft:lead 16";

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scattered_scenarios(
        (vanilla, None),
        (ours, None),
        "leashes",
        &[(OPERATOR, tethers), (OPERATOR, leash)],
    )
}

fn run(session: &mut Session, command: &str) {
    commands::run(session, &[command]);
}

fn last_of(session: &Session, name: &str) -> i32 {
    let kind = type_id(name);
    session
        .transcript
        .spawned
        .iter()
        .rev()
        .find(|(_, spawned)| *spawned == kind)
        .map(|(id, _)| *id)
        .expect("the entity was spawned")
}

fn summon(session: &mut Session, command: &str) -> i32 {
    run(session, command);
    last_of(session, PIG)
}

fn use_on(target: i32, secondary: bool) -> Vec<u8> {
    play::interact(&play::InteractRequest {
        entity: target,
        hand: 0,
        location: [0.0, 0.5, 0.0],
        secondary,
    })
}

fn leash(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    for command in SETUP {
        run(session, command);
    }
    pull(session);
    untie(session);
    pass_on(session);
    restore(session);
    bind(session);
}

fn tethers(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    session.transcript.attributes_last = true;
    commands::run(session, TETHERS);
    step_ticks(session, TETHER_TICKS);
    commands::run(session, TETHERED);
    step_ticks(session, 1);
    commands::run(session, RELINKED);
    run(session, "kill @e[tag=tether]");
    step_ticks_at_once(session, DEATH_TICKS);
    commands::run(session, &["gamerule entity_drops true", "tick unfreeze"]);
}

fn kill(session: &mut Session, selector: &str) {
    run(session, &format!("kill {selector}"));
    step_ticks_at_once(session, DEATH_TICKS);
}

fn pull(session: &mut Session) {
    let pulled = summon(session, PULLED);
    session.step("leashes a pig", &[use_on(pulled, false)], SETTLE);
    run(
        session,
        r#"tellraw @s {"nbt":"leash","entity":"@e[tag=pulled,limit=1]"}"#,
    );
    run(
        session,
        "execute as @e[tag=pulled] on leasher run say leashed",
    );
    for command in PULLS {
        run(session, command);
        step_ticks(session, PULL_TICKS);
    }
    run(session, "kill @e[type=item]");
    run(session, "tp @s 0.5 -60 0.5");
    run(
        session,
        r#"tellraw @s {"nbt":"Motion","entity":"@e[tag=pulled,limit=1]"}"#,
    );
    run(
        session,
        r#"tellraw @s {"nbt":"Rotation","entity":"@e[tag=pulled,limit=1]"}"#,
    );
    kill(session, "@e[tag=pulled]");
    twist(session);
}

fn twist(session: &mut Session) {
    for command in TWISTED {
        run(session, command);
    }
    step_ticks(session, TWIST_TICKS);
    for key in ["Motion", "Rotation", "leash"] {
        run(
            session,
            &format!(r#"tellraw @s {{"nbt":"{key}","entity":"@e[tag=twisted,limit=1]"}}"#),
        );
    }
    kill(session, "@e[tag=far]");
    run(session, "kill @e[type=item]");
    run(session, "forceload remove 192 0");
}

fn untie(session: &mut Session) {
    let voiced = summon(session, VOICED);
    session.step("leashes a voiced pig", &[use_on(voiced, false)], SETTLE);
    session.step("unties it", &[use_on(voiced, false)], SETTLE);
    session.step("leashes it again", &[use_on(voiced, false)], SETTLE);
    run(session, "gamemode creative");
    session.step("unties it in creative", &[use_on(voiced, false)], SETTLE);
    session.step("leashes it in creative", &[use_on(voiced, false)], SETTLE);
    run(session, "gamemode survival");
    run(session, SHEARS);
    session.step("shears the leash off", &[use_on(voiced, false)], SETTLE);
    session.step("shears an unleashed pig", &[use_on(voiced, false)], SETTLE);
    run(session, LEADS);
    run(session, "kill @e[type=item]");
    kill(session, "@e[tag=voiced]");
}

fn pass_on(session: &mut Session) {
    let pulled = summon(session, PULLED);
    let partner = summon(session, PARTNER);
    session.step("leashes a pig", &[use_on(pulled, false)], SETTLE);
    session.step(
        "passes the leash to another pig",
        &[use_on(partner, true)],
        SETTLE,
    );
    step_ticks(session, PULL_TICKS);
    session.step(
        "sneaks with nothing to pass",
        &[use_on(partner, true)],
        SETTLE,
    );
    session.step("stands up", &[play::player_input(false)], SETTLE);
    session.step("unties the partner", &[use_on(partner, false)], SETTLE);
    kill(session, "@e[tag=pulled]");
    kill(session, "@e[tag=partner]");
}

fn restore(session: &mut Session) {
    let held = format!(
        r#"summon pig -2.5 -60 -2.5 {{NoAI:1b,Silent:1b,DeathLootTable:"minecraft:empty",Tags:["held"],leash:{{UUID:{}}}}}"#,
        uuid_array(OPERATOR)
    );
    run(session, &held);
    step_ticks(session, 1);
    run(
        session,
        r#"tellraw @s {"nbt":"leash","entity":"@e[tag=held,limit=1]"}"#,
    );
    run(
        session,
        r#"summon pig -4.5 -60 -4.5 {NoAI:1b,Silent:1b,DeathLootTable:"minecraft:empty",Tags:["knotted"],leash:[I;-6,-60,-4]}"#,
    );
    step_ticks(session, 1);
    let knot = last_of(session, KNOT);
    run(session, "tp @s -3.5 -60 -3.5");
    session.step("ties its pig to the knot", &[use_on(knot, false)], SETTLE);
    session.step(
        "takes both pigs from the knot",
        &[use_on(knot, false)],
        SETTLE,
    );
    step_ticks(session, 1);
    run(
        session,
        r#"summon pig 3.5 -60 -6.5 {NoAI:1b,Silent:1b,DeathLootTable:"minecraft:empty",Tags:["lost"],leash:{UUID:[I;1,2,3,4]}}"#,
    );
    step_ticks_at_once(session, LOST_TICKS);
}

fn bind(session: &mut Session) {
    let clicks = Sequence::default();
    let fence = [-6, -60, -5];
    let click = || clicks.click(MAIN_HAND, fence, Direction::East, [1.0, 0.5, 0.5]);
    session.step("ties both pigs to a fence", &[click()], SETTLE);
    session.step("clicks the fence with nothing leashed", &[click()], SETTLE);
    let knot = last_of(session, KNOT);
    session.step("takes the pigs back", &[use_on(knot, false)], SETTLE);
    session.step(
        "sneaks and ties them with the lead",
        &[play::player_input(true), click()],
        SETTLE,
    );
    session.step("stands up again", &[play::player_input(false)], SETTLE);
    run(session, "tp @s 0.5 -60 0.5");
    run(session, "setblock -6 -60 -5 minecraft:air");
    step_ticks_at_once(session, LOST_TICKS);
    run(session, "kill @e[type=item]");
    run(
        session,
        r#"summon pig -4.5 -60 -6.5 {NoAI:1b,Silent:1b,DeathLootTable:"minecraft:empty",Tags:["knotted"],leash:[I;-6,-60,-6]}"#,
    );
    step_ticks(session, 1);
    let knot = last_of(session, KNOT);
    run(session, "tp @s -3.5 -60 -3.5");
    session.step("breaks the knot", &[play::attack(knot), punch()], SETTLE);
    step_ticks(session, 1);
    run(session, "kill @e[type=item]");
    run(session, "tp @s 0.5 -60 8.5");
    kill(session, "@e[type=pig]");
}
