use std::net::SocketAddr;
use std::time::Duration;

use super::farm::{alone, commands, freeze};
use super::mobs::use_on;
use super::party::{Party, compare_parties};
use super::players::OPERATOR;

const SETTLE: Duration = Duration::from_millis(1500);
const HERD: &[&str] = &[
    r#"summon sniffer ~3 ~ ~ {NoAI:1b,Silent:1b,Tags:["adult"]}"#,
    r#"summon sniffer ~-3 ~ ~3 {NoAI:1b,Silent:1b,Tags:["baby"],Age:-48000}"#,
    r#"summon sniffer ~3 ~ ~-4 {NoAI:1b,Silent:1b,Tags:["explorer"],Brain:{memories:{"minecraft:sniffer_explored_positions":{value:[{dimension:"minecraft:overworld",pos:[I;1,2,3]},{dimension:"minecraft:the_nether",pos:[I;-4,5,-6]}]}}}}"#,
];
const HURTS: &[&str] = &["damage @e[tag=adult,limit=1] 2 minecraft:magic"];
const SEEDS: &[&str] =
    &["item replace entity @s weapon.mainhand with minecraft:torchflower_seeds 4"];
const EGG: &[&str] = &["item replace entity @s weapon.mainhand with minecraft:sniffer_spawn_egg"];
const RECORDS: &[&str] = &[
    "execute if entity @e[tag=adult,nbt={InLove:600,Health:12.0f}]",
    "execute if entity @e[tag=baby,nbt={Age:-43200}]",
    "execute if entity @e[type=sniffer,tag=!adult,tag=!baby,tag=!explorer,nbt={Age:-48000}]",
    r#"execute if entity @e[tag=explorer,nbt={Brain:{memories:{"minecraft:sniffer_explored_positions":{value:[{dimension:"minecraft:overworld",pos:[I;1,2,3]},{dimension:"minecraft:the_nether",pos:[I;-4,5,-6]}]}}}}]"#,
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), "sniffers", herd)
}

fn herd(party: &mut Party<'_>) {
    alone(party);
    freeze(party);
    let sniffers = commands(party, HERD, SETTLE);
    let [adult, baby, explorer] = sniffers[..] else {
        panic!("three sniffers were summoned");
    };
    commands(party, HURTS, SETTLE);
    commands(party, SEEDS, SETTLE);
    party.step_for(
        OPERATOR,
        "feeds the adult sniffer",
        &[use_on(adult)],
        SETTLE,
    );
    party.step_for(OPERATOR, "feeds the baby sniffer", &[use_on(baby)], SETTLE);
    commands(party, EGG, SETTLE);
    party.mask_mob_heads(true);
    party.step_for(
        OPERATOR,
        "uses a spawn egg on a sniffer",
        &[use_on(explorer)],
        SETTLE,
    );
    party.mask_mob_heads(false);
    commands(party, RECORDS, SETTLE);
}
