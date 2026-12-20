use std::net::SocketAddr;
use std::time::Duration;

use super::farm::{alone, commands, freeze};
use super::mobs::use_on;
use super::party::{Party, compare_parties};
use super::players::OPERATOR;

const SETTLE: Duration = Duration::from_millis(1500);
const STEPPING: Duration = Duration::from_millis(9000);
const SHELLS: &[&str] = &[
    r#"summon armadillo ~3 ~ ~ {NoAI:1b,Tags:["idle"],scute_time:500}"#,
    r#"summon armadillo ~3 ~ ~2 {NoAI:1b,Tags:["scared"],state:"scared",scute_time:900,Age:-24000}"#,
    r#"summon armadillo ~4 ~ ~-2 {NoAI:1b,state:"unrolling",scute_time:7,InLove:30,Brain:{memories:{"minecraft:danger_detected_recently":{value:1b,ttl:60L}}}}"#,
    r#"summon armadillo ~-3 ~ ~2 {NoAI:1b,state:"nosuch",scute_time:3,Rotation:[90f,0f]}"#,
    r#"summon armadillo ~-3 ~ ~-3 {NoAI:1b,scute_time:400}"#,
];
const BROKEN: &[&str] = &[
    r#"summon pig ~-6 ~ ~-6 {NoAI:1b,leash:{UUID:[I;1,2]}}"#,
    r#"summon pig ~-6 ~ ~-4 {NoAI:1b,leash:"post"}"#,
    r#"summon pig ~-6 ~ ~-2 {NoAI:1b,drop_chances:{head:-1f,tail:0.5f,feet:"all",chest:1f},leash:[I;1,2]}"#,
    r#"summon pig ~-6 ~ ~ {NoAI:1b,drop_chances:[1f]}"#,
    r#"summon pig ~-6 ~ ~2 {NoAI:1b,active_effects:[{id:"minecraft:speed",duration:200,amplifier:300},{id:"minecraft:nosuch"},{duration:5},"haste"]}"#,
    r#"summon pig ~-6 ~ ~4 {NoAI:1b,active_effects:{id:"minecraft:speed"}}"#,
];
const HURTS: &[&str] = &[
    "damage @e[tag=idle,limit=1] 3 minecraft:magic",
    "damage @e[tag=scared,limit=1] 3 minecraft:magic",
];
const BRUSH: &[&str] = &["item replace entity @s weapon.mainhand with minecraft:brush"];
const FOOD: &[&str] = &["item replace entity @s weapon.mainhand with minecraft:spider_eye 4"];
const ROLLER: &[&str] = &[
    "execute align xyz run fill ~10 ~-1 ~-1 ~12 ~1 ~1 minecraft:stone hollow",
    r#"execute align xyz positioned ~11.5 ~ ~0.5 run summon armadillo ~ ~ ~ {Tags:["roller"],scute_time:60,Brain:{memories:{"minecraft:gaze_cooldown_ticks":{value:5000}}}}"#,
    "damage @e[tag=roller,limit=1] 2 minecraft:magic by @s",
];
const STEP: &[&str] = &["tick step 130"];
const RESET: &[&str] = &[
    "execute store result entity @e[tag=roller,limit=1] scute_time int 9000 run difficulty",
    "kill @e[type=item]",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), "armadillos", roll)
}

fn roll(party: &mut Party<'_>) {
    alone(party);
    freeze(party);
    commands(party, ROLLER, SETTLE);
    commands(party, STEP, STEPPING);
    commands(party, RESET, SETTLE);
    let shells = commands(party, SHELLS, SETTLE);
    commands(party, HURTS, SETTLE);
    let [idle, scared, unrolling, nosuch, spare] = shells[..] else {
        panic!("five armadillos were summoned");
    };
    commands(party, BRUSH, SETTLE);
    for (label, target) in [
        ("idle", idle),
        ("scared baby", scared),
        ("unrolling", unrolling),
        ("defaulted", nosuch),
        ("spare", spare),
    ] {
        party.step_for(
            OPERATOR,
            &format!("brushes the {label} armadillo"),
            &[use_on(target)],
            SETTLE,
        );
    }
    commands(party, FOOD, SETTLE);
    for (label, target) in [
        ("scared baby", scared),
        ("unrolling", unrolling),
        ("defaulted", nosuch),
    ] {
        party.step_for(
            OPERATOR,
            &format!("feeds the {label} armadillo"),
            &[use_on(target)],
            SETTLE,
        );
    }
    commands(party, BROKEN, SETTLE);
}
