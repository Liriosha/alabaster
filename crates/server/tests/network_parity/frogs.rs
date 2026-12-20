use std::net::SocketAddr;
use std::time::Duration;

use super::farm::{alone, commands, freeze};
use super::mobs::use_on;
use super::party::{Party, compare_parties};
use super::players::OPERATOR;

const SETTLE: Duration = Duration::from_millis(1500);
const POND: &[&str] = &[
    r#"summon frog ~3 ~ ~ {NoAI:1b,Tags:["temperate"]}"#,
    r#"summon frog ~3 ~ ~3 {NoAI:1b,Tags:["warm"],variant:"minecraft:warm"}"#,
    r#"summon frog ~-3 ~ ~3 {NoAI:1b,Tags:["cold"],variant:"minecraft:cold",InLove:40,Brain:{memories:{"minecraft:is_pregnant":{value:{}}}}}"#,
    r#"summon frog ~-3 ~ ~-3 {NoAI:1b,Tags:["aged"],Age:-24000}"#,
];
const HURTS: &[&str] = &[
    "damage @e[tag=temperate,limit=1] 2 minecraft:magic",
    "damage @e[tag=warm,limit=1] 2 minecraft:magic",
];
const SLIME: &[&str] = &["item replace entity @s weapon.mainhand with minecraft:slime_ball 4"];
const RECORDS: &[&str] = &[
    r#"execute if entity @e[tag=warm,nbt={variant:"minecraft:warm"}]"#,
    r#"execute if entity @e[tag=temperate,nbt={variant:"minecraft:temperate"}]"#,
    r#"execute if entity @e[tag=cold,nbt={Brain:{memories:{"minecraft:is_pregnant":{}}}}]"#,
    "execute if entity @e[tag=aged,nbt={Age:-24000}]",
    "execute if entity @e[tag=aged,nbt={InLove:600}]",
    "execute if entity @e[tag=cold,nbt={InLove:40}]",
    r#"execute if entity @e[tag=temperate,nbt={Brain:{memories:{"minecraft:long_jump_cooling_down":{}}}}]"#,
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), "frogs", pond)
}

fn pond(party: &mut Party<'_>) {
    alone(party);
    freeze(party);
    let frogs = commands(party, POND, SETTLE);
    let [temperate, warm, cold, aged] = frogs[..] else {
        panic!("four frogs were summoned");
    };
    commands(party, HURTS, SETTLE);
    commands(party, SLIME, SETTLE);
    for (label, target) in [
        ("temperate", temperate),
        ("aged", aged),
        ("loving", cold),
        ("warm", warm),
    ] {
        party.step_for(
            OPERATOR,
            &format!("feeds the {label} frog"),
            &[use_on(target)],
            SETTLE,
        );
    }
    commands(party, RECORDS, SETTLE);
}
