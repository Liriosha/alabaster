use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::Reader;

use super::commands;
use super::interaction::Sequence;
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

pub const GROUP: &str = "block-hits";
const NAME_LENGTH: usize = 32767;
const UUID_LENGTH: usize = 36;
const ADD_MEMBERS: u8 = 3;
const REMOVE_MEMBERS: u8 = 4;
const SETTLE: Duration = Duration::from_millis(1000);
const STONE: [i32; 3] = [2, -60, 0];
const AIR: [i32; 3] = [2, -60, 1];

const SCENE: &[&str] = &[
    "gamerule random_tick_speed 0",
    "tp @s 0.5 -60 0.5 -90 0",
    "setblock 2 -60 0 minecraft:stone",
    "setblock 2 -60 1 minecraft:air",
    "gamemode survival",
    r#"item replace entity @s weapon.mainhand with wooden_pickaxe[enchantments={"hits:knock":1}]"#,
];
const WORN: &[&str] = &["data get entity @s SelectedItem", "effect clear @s"];
const OFFHAND: &[&str] = &[
    "item replace entity @s weapon.offhand from entity @s weapon.mainhand",
    "item replace entity @s weapon.mainhand with air",
];
const CREATIVE: &[&str] = &[
    "item replace entity @s weapon.mainhand from entity @s weapon.offhand",
    "item replace entity @s weapon.offhand with air",
    "gamemode creative",
];
const LOOKS: &[&str] = &[
    "execute if block 2 -60 0 minecraft:air",
    "data get entity @s SelectedItem",
];
const DONE: &[&str] = &["effect clear @s", "clear @s", "gamemode survival"];

const FORMS_SCENE: &[&str] = &[
    "gamerule random_tick_speed 0",
    "tp @s 0.5 -60 0.5 -90 0",
    "setblock 2 -60 0 minecraft:stone",
    "setblock 2 -59 0 minecraft:barrel",
    "setblock 2 -60 1 minecraft:dirt",
    "team add red",
    "team join red @s",
    "scoreboard objectives add hits dummy",
    "scoreboard objectives add pulse dummy",
    "gamemode survival",
    r#"item replace entity @s weapon.mainhand with wooden_pickaxe[enchantments={"hits:forms":2}]"#,
];
const FORMS_EFFECTS: &[&str] = &[
    r#"execute if entity @s[nbt={active_effects:[{id:"minecraft:speed",amplifier:1b}]}]"#,
    r#"execute if entity @s[nbt={active_effects:[{id:"minecraft:haste"}]}]"#,
    r#"execute if entity @s[nbt={active_effects:[{id:"minecraft:jump_boost"}]}]"#,
    r#"execute if entity @s[nbt={active_effects:[{id:"minecraft:slow_falling"}]}]"#,
    r#"execute if entity @s[nbt={active_effects:[{id:"minecraft:water_breathing"}]}]"#,
    r#"execute if entity @s[nbt={active_effects:[{id:"minecraft:night_vision"}]}]"#,
    "execute if entity @e[type=marker,team=red]",
    "execute if block 2 -57 0 minecraft:gold_block",
    "execute if block 2 -57 1 minecraft:gold_block",
    "execute if block 2 -59 0 minecraft:barrel[open=true]",
    "effect clear @s",
    "kill @e[type=marker]",
    "setblock 2 -57 0 minecraft:air",
    "setblock 2 -57 1 minecraft:air",
    "setblock 2 -59 0 minecraft:barrel",
];
const SCORED: &[&str] = &["scoreboard players set @s hits 1"];
const THIRD_LEVEL: &[&str] = &[
    r#"item replace entity @s weapon.mainhand with wooden_pickaxe[enchantments={"hits:forms":3}]"#,
];
const SHAPED: &[&str] = &[
    "gamerule natural_health_regeneration false",
    r#"item replace entity @s weapon.mainhand with stone_pickaxe[enchantments={"hits:shapes":1}]"#,
];
const SHAPES: &[&str] = &[
    "execute if block 2 -57 0 minecraft:oak_log[axis=x]",
    "execute if block 2 -57 1 minecraft:air",
    "execute if block 2 -55 0 minecraft:diamond_block",
    "execute if block 3 -55 0 minecraft:gold_block",
    "execute if block 4 -55 0 minecraft:air",
    "data get entity @s Health",
    "fill 0 -55 -2 4 -55 2 minecraft:air",
    "setblock 2 -57 0 minecraft:air",
    "effect give @s minecraft:instant_health 1 10",
    "gamerule natural_health_regeneration true",
];
const SHOD: &[&str] = &[
    "item replace entity @s weapon.mainhand with air",
    r#"item replace entity @s armor.feet with leather_boots[enchantments={"hits:worn":1}]"#,
    r#"execute if entity @s[nbt={active_effects:[{id:"minecraft:resistance"}]}]"#,
    "data get entity @s foodExhaustionLevel",
    "effect clear @s",
    r#"item replace entity @s armor.feet with iron_boots[enchantments={"hits:worn":1}]"#,
    r#"execute if entity @s[nbt={active_effects:[{id:"minecraft:resistance"}]}]"#,
    "scoreboard players set @s pulse 1",
];
const PULSED: &[&str] = &[
    "scoreboard players get @s pulse",
    r#"execute if entity @s[nbt={active_effects:[{id:"minecraft:luck",amplifier:2b}]}]"#,
];
const FORMS_DONE: &[&str] = &[
    "effect clear @s",
    "clear @s",
    "team remove red",
    "scoreboard objectives remove hits",
    "scoreboard objectives remove pulse",
    "setblock 2 -59 0 minecraft:air",
    "setblock 2 -60 1 minecraft:air",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        GROUP,
        &[(OPERATOR, knocks), (OPERATOR, forms)],
    )
}

pub fn masked_members(packet: &[u8]) -> Option<String> {
    let mut reader = Reader::new(packet);
    reader.varint().ok()?;
    let team = reader.utf(NAME_LENGTH).ok()?;
    let method = reader.u8().ok()?;
    let change = match method {
        ADD_MEMBERS => "adds",
        REMOVE_MEMBERS => "removes",
        _ => return None,
    };
    let count = reader.varint().ok()?;
    let members: Option<Vec<String>> = (0..count).map(|_| reader.utf(NAME_LENGTH).ok()).collect();
    let shown: Vec<&str> = members
        .as_ref()?
        .iter()
        .map(|member| {
            if member.len() == UUID_LENGTH {
                "a random uuid"
            } else {
                member.as_str()
            }
        })
        .collect();
    Some(format!(
        "set_player_team {team} {change} {}",
        shown.join(", ")
    ))
}

fn forms(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    session.transcript.mask_team_members = true;
    commands::run(session, FORMS_SCENE);
    let hand = Sequence::default();
    session.step(
        "hits stone under a barrel",
        &[hand.start(STONE), hand.abort(STONE)],
        SETTLE,
    );
    commands::run(session, FORMS_EFFECTS);
    commands::run(session, SCORED);
    session.step(
        "hits dirt with a score",
        &[hand.start(AIR), hand.abort(AIR)],
        SETTLE,
    );
    commands::run(session, FORMS_EFFECTS);
    commands::run(session, THIRD_LEVEL);
    session.step(
        "hits stone at the third level",
        &[hand.start(STONE), hand.abort(STONE)],
        SETTLE,
    );
    commands::run(session, FORMS_EFFECTS);
    commands::run(session, SHAPED);
    session.step(
        "hits stone with shaped effects",
        &[hand.start(STONE), hand.abort(STONE)],
        SETTLE,
    );
    commands::run(session, SHAPES);
    commands::run(session, SHOD);
    session.listen("the tick effect runs its function", SETTLE);
    commands::run(session, PULSED);
    commands::run(session, FORMS_DONE);
}

fn knocks(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    commands::run(session, SCENE);
    let hand = Sequence::default();
    session.step(
        "hits stone",
        &[hand.start(STONE), hand.abort(STONE)],
        SETTLE,
    );
    commands::run(session, WORN);
    session.step("hits air", &[hand.start(AIR), hand.abort(AIR)], SETTLE);
    commands::run(session, WORN);
    commands::run(session, OFFHAND);
    session.step(
        "hits stone with the pickaxe in the offhand",
        &[hand.start(STONE), hand.abort(STONE)],
        SETTLE,
    );
    commands::run(session, WORN);
    commands::run(session, CREATIVE);
    session.step("breaks stone in creative", &[hand.start(STONE)], SETTLE);
    commands::run(session, LOOKS);
    commands::run(session, DONE);
}
