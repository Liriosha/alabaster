use std::net::SocketAddr;
use std::time::Duration;

use super::farm::{alone, commands, freeze};
use super::mobs::use_on;
use super::party::{Party, compare_parties};
use super::players::OPERATOR;

const SETTLE: Duration = Duration::from_millis(1500);
const STEPPING: Duration = Duration::from_millis(3000);
const CELL: &[&str] = &[
    "execute align xyz run fill ~10 ~-1 ~-1 ~12 ~1 ~1 minecraft:stone hollow",
    r#"execute align xyz positioned ~11.5 ~ ~0.5 run summon axolotl ~ ~ ~ {Tags:["dry"],Silent:1b,Air:-17s}"#,
];
const STEP: &[&str] = &[
    "tick step 10",
    "execute if entity @e[tag=dry,nbt={Health:12.0f}]",
];
const TANK: &[&str] = &[
    r#"summon axolotl ~3 ~ ~ {NoAI:1b,Tags:["lucy"]}"#,
    r#"summon axolotl ~3 ~ ~3 {NoAI:1b,Tags:["cyan"],Variant:3}"#,
    r#"summon axolotl ~-3 ~ ~3 {NoAI:1b,Tags:["odd"],Variant:9}"#,
    r#"summon axolotl ~-3 ~ ~-3 {NoAI:1b,Tags:["bucketed"],Variant:2,Age:-100,Brain:{memories:{"minecraft:has_hunting_cooldown":{value:1b,ttl:900L}}}}"#,
    r#"summon axolotl ~ ~ ~-3 {NoAI:1b,Tags:["baby"],Variant:1,Age:-24000,FromBucket:1b}"#,
];
const HURTS: &[&str] = &[
    "damage @e[tag=lucy,limit=1] 2 minecraft:magic",
    "damage @e[tag=cyan,limit=1] 2 minecraft:magic",
];
const FISH: &[&str] =
    &["item replace entity @s weapon.mainhand with minecraft:tropical_fish_bucket"];
const RECORDS: &[&str] = &[
    "execute if entity @e[tag=cyan,nbt={Variant:3}]",
    "execute if entity @e[tag=odd,nbt={Variant:0}]",
    "execute if entity @e[tag=lucy,nbt={Variant:0,FromBucket:0b,InLove:600}]",
    "execute if entity @e[tag=baby,nbt={Variant:1,FromBucket:1b,Age:-21600}]",
    "execute unless entity @e[tag=bucketed]",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), "axolotls", tank)
}

fn tank(party: &mut Party<'_>) {
    alone(party);
    freeze(party);
    commands(party, CELL, SETTLE);
    commands(party, STEP, STEPPING);
    let axolotls = commands(party, TANK, SETTLE);
    let [lucy, _, _, bucketed, baby] = axolotls[..] else {
        panic!("five axolotls were summoned");
    };
    commands(party, HURTS, SETTLE);
    commands(party, FISH, SETTLE);
    party.step_for(OPERATOR, "feeds the lucy axolotl", &[use_on(lucy)], SETTLE);
    party.step_for(
        OPERATOR,
        "buckets the young axolotl",
        &[use_on(bucketed)],
        SETTLE,
    );
    commands(party, FISH, SETTLE);
    party.step_for(OPERATOR, "feeds the baby axolotl", &[use_on(baby)], SETTLE);
    commands(party, RECORDS, SETTLE);
}
