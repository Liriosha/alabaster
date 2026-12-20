use std::net::SocketAddr;
use std::time::Duration;

use super::commands::{self, command_in_phase, step_ticks_in_phase, synced_command};
use super::farm::entity_kind;
use super::join::Session;
use super::mobs::use_on;
use super::players::OPERATOR;
use super::scenario::compare_scattered_scenarios;

const SETTLE: Duration = Duration::from_millis(1500);
const POOL: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule mob_drops false",
    "difficulty hard",
    "gamerule advance_time false",
    "time set midnight",
    "gamemode creative",
    "tp @s 0.5 -60 0.5 -90 0",
    "tick freeze",
];
const KEPT: &str = r#"summon zombie_villager 2.5 -60 0.5 {NoAI:1b,Rotation:[0f,0f],Tags:["kept"],UUID:[I;5,5,5,5],Xp:5,VillagerData:{type:"minecraft:desert",profession:"minecraft:farmer",level:2}}"#;
const BABY: &[&str] = &[
    r#"summon zombie_villager 2.5 -60 2.5 {NoAI:1b,IsBaby:1b,Rotation:[0f,0f],VillagerData:{type:"minecraft:snow",profession:"minecraft:none",level:1}}"#,
];
const SETTLE_TICKS: u64 = 2;
const LOOKS: &[&str] = &[
    "execute if entity @e[tag=kept,nbt={VillagerDataFinalized:1b,Xp:5,ConversionTime:-1}]",
    "data get entity @e[tag=kept,limit=1] VillagerData",
    "data merge entity @e[tag=kept,limit=1] {ConversionTime:6000}",
    "damage @e[tag=kept,limit=1] 1 minecraft:generic",
    "damage @e[type=zombie_villager,tag=!kept,limit=1] 1 minecraft:generic",
    "kill @e[type=zombie_villager]",
];
const DYING_TICKS: u64 = 25;
const APPLES: &[&str] = &["give @s minecraft:golden_apple 2", "gamemode survival"];
const SICK: &str = r#"summon zombie_villager 2.5 -60 0.5 {NoAI:1b,Rotation:[0f,0f],Tags:["sick"],VillagerData:{type:"minecraft:swamp",profession:"minecraft:farmer",level:1}}"#;
const WEAKEN: &[&str] = &["effect give @e[tag=sick,limit=1] minecraft:weakness 100 0"];
const STARTED: &[&str] = &[
    r#"execute if entity @e[tag=sick,nbt={active_effects:[{id:"minecraft:strength"}]}]"#,
    r#"execute unless entity @e[tag=sick,nbt={active_effects:[{id:"minecraft:weakness"}]}]"#,
    "clear @s minecraft:golden_apple 0",
    "effect clear @e[tag=sick,limit=1] minecraft:strength",
];
const HEALING: &str = r#"summon zombie_villager 2.5 -60 3.5 {NoAI:1b,Rotation:[0f,0f],Tags:["healing"],ConversionTime:3,Xp:9,VillagerData:{type:"minecraft:taiga",profession:"minecraft:armorer",level:3},equipment:{head:{id:"minecraft:iron_helmet"}},drop_chances:{head:2.0f}}"#;
const CURE_TICKS: u64 = 5;
const CURED: &[&str] = &[
    r#"execute if entity @e[type=villager,tag=healing,nbt={Xp:9,VillagerDataFinalized:1b,VillagerData:{type:"minecraft:taiga",profession:"minecraft:armorer",level:3},active_effects:[{id:"minecraft:nausea"}]}]"#,
    "execute unless entity @e[type=zombie_villager,tag=healing]",
    r#"execute if entity @e[type=item,nbt={Item:{id:"minecraft:iron_helmet"}}]"#,
    "kill @e[type=!player]",
];
const VICTIM: &str = r#"summon villager 2.5 -60 0.5 {NoAI:1b,Silent:1b,Rotation:[0f,0f],Tags:["victim"],Xp:7,VillagerData:{type:"minecraft:savanna",profession:"minecraft:farmer",level:2}}"#;
const KILLER: &[&str] =
    &[r#"summon zombie 2.5 -60 2.5 {NoAI:1b,Rotation:[0f,0f],Tags:["killer"]}"#];
const BITE: &[&str] =
    &["damage @e[tag=victim,limit=1] 100 minecraft:mob_attack by @e[tag=killer,limit=1]"];
const BITE_TICKS: u64 = 3;
const ZOMBIFIED: &[&str] = &[
    r#"execute if entity @e[type=zombie_villager,tag=victim,nbt={Xp:7,VillagerDataFinalized:1b,VillagerData:{type:"minecraft:savanna",profession:"minecraft:farmer",level:2}}]"#,
    "execute unless entity @e[type=villager]",
    "kill @e[type=!player]",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scattered_scenarios(
        (vanilla, None),
        (ours, None),
        "zombie-villagers",
        &[(OPERATOR, saved), (OPERATOR, cured), (OPERATOR, zombified)],
    )
}

fn saved(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    commands::run(session, POOL);
    let summoned = synced_command(session, KEPT, SETTLE);
    commands::run(session, BABY);
    step_ticks_in_phase(session, summoned, SETTLE_TICKS);
    commands::run(session, LOOKS);
    step_ticks_in_phase(session, summoned, DYING_TICKS);
}

fn cured(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    session.transcript.mask_hatched = true;
    commands::run(session, POOL);
    commands::run(session, APPLES);
    let summoned = synced_command(session, SICK, SETTLE);
    let kind = entity_kind("minecraft:zombie_villager");
    let sick = session
        .transcript
        .spawned
        .iter()
        .rev()
        .find(|(_, spawned)| *spawned == kind)
        .map(|(id, _)| *id)
        .expect("the zombie villager was seen");
    step_ticks_in_phase(session, summoned, SETTLE_TICKS);
    session.step("feeds an apple without weakness", &[use_on(sick)], SETTLE);
    commands::run(session, WEAKEN);
    session.step("feeds an apple under weakness", &[use_on(sick)], SETTLE);
    commands::run(session, STARTED);
    command_in_phase(session, summoned, HEALING, SETTLE);
    step_ticks_in_phase(session, summoned, CURE_TICKS);
    commands::run(session, CURED);
    step_ticks_in_phase(session, summoned, DYING_TICKS);
}

fn zombified(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    session.transcript.mask_hatched = true;
    commands::run(session, POOL);
    let summoned = synced_command(session, VICTIM, SETTLE);
    commands::run(session, KILLER);
    step_ticks_in_phase(session, summoned, SETTLE_TICKS);
    commands::run(session, BITE);
    step_ticks_in_phase(session, summoned, BITE_TICKS);
    commands::run(session, ZOMBIFIED);
    step_ticks_in_phase(session, summoned, DYING_TICKS);
}
