use std::net::SocketAddr;
use std::time::Duration;

use super::commands::{step_ticks_in_phase, synced_command};
use super::farm::{alone, commands, freeze};
use super::mobs::use_on;
use super::party::{Party, compare_parties};
use super::players::OPERATOR;

const SETTLE: Duration = Duration::from_millis(1500);
const HERD: &[&str] = &[
    r#"summon goat ~3 ~ ~ {NoAI:1b,Tags:["plain"]}"#,
    r#"summon goat ~3 ~ ~3 {NoAI:1b,Tags:["screamer"],IsScreamingGoat:1b,HasLeftHorn:0b}"#,
    r#"summon goat ~-3 ~ ~3 {NoAI:1b,Tags:["kid"],Age:-24000}"#,
    r#"summon goat ~-3 ~ ~-3 {NoAI:1b,Tags:["lover"],HasRightHorn:0b,InLove:40}"#,
];
const HURTS: &[&str] = &[
    "damage @e[tag=plain,limit=1] 2 minecraft:magic",
    "damage @e[tag=screamer,limit=1] 2 minecraft:magic",
];
const BUCKETS: &[&str] = &["item replace entity @s weapon.mainhand with minecraft:bucket 4"];
const WHEAT: &[&str] = &["item replace entity @s weapon.mainhand with minecraft:wheat 4"];
const RECORDS: &[&str] = &[
    "execute if entity @e[tag=screamer,nbt={IsScreamingGoat:1b,HasLeftHorn:0b,HasRightHorn:1b}]",
    "execute if entity @e[tag=lover,nbt={IsScreamingGoat:0b,HasLeftHorn:1b,HasRightHorn:0b}]",
    r#"execute if entity @e[tag=kid,nbt={attributes:[{id:"minecraft:attack_damage",base:1.0d}]}]"#,
    r#"execute if entity @e[tag=plain,nbt={attributes:[{id:"minecraft:attack_damage"}]}]"#,
    r#"execute if entity @e[tag=plain,nbt={Brain:{memories:{"minecraft:long_jump_cooling_down":{}}}}]"#,
];
const SHAFT: &[&str] =
    &["execute align xyz run fill ~10 ~-1 ~-1 ~12 ~22 ~1 minecraft:stone hollow"];
const FALLER: &str = r#"execute align xyz positioned ~11.5 ~20 ~0.5 run summon goat ~ ~ ~ {Tags:["faller"],Brain:{memories:{"minecraft:long_jump_cooling_down":{value:5000},"minecraft:ram_cooldown_ticks":{value:5000}}}}"#;
const FALL_TICKS: u64 = 60;
const LANDED: &[&str] = &[
    "execute if entity @e[tag=faller,nbt={Health:5.0f}]",
    r#"execute if entity @e[tag=faller,nbt={Brain:{memories:{"minecraft:ram_cooldown_ticks":{}}}}]"#,
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), "goats", herd)
}

fn herd(party: &mut Party<'_>) {
    alone(party);
    freeze(party);
    commands(party, SHAFT, SETTLE);
    let session = party.session(OPERATOR);
    let summoned = synced_command(session, FALLER, SETTLE);
    step_ticks_in_phase(session, summoned, FALL_TICKS);
    commands(party, LANDED, SETTLE);
    let goats = commands(party, HERD, SETTLE);
    let [plain, screamer, kid, lover] = goats[..] else {
        panic!("four goats were summoned");
    };
    commands(party, HURTS, SETTLE);
    commands(party, BUCKETS, SETTLE);
    for (label, target) in [("plain", plain), ("screaming", screamer), ("baby", kid)] {
        party.step_for(
            OPERATOR,
            &format!("milks the {label} goat"),
            &[use_on(target)],
            SETTLE,
        );
    }
    commands(party, WHEAT, SETTLE);
    for (label, target) in [("plain", plain), ("baby", kid), ("loving", lover)] {
        party.step_for(
            OPERATOR,
            &format!("feeds the {label} goat"),
            &[use_on(target)],
            SETTLE,
        );
    }
    commands(party, RECORDS, SETTLE);
}
