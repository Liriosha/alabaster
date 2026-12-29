use std::net::SocketAddr;
use std::time::Duration;

use super::farm::{alone, commands, freeze};
use super::interaction::select;
use super::mobs::use_on;
use super::party::{Party, compare_parties};
use super::players::{OPERATOR, uuid_array};

const SETTLE: Duration = Duration::from_millis(1500);
const DYING: Duration = Duration::from_millis(3500);
const BONE: i16 = 0;
const BEEF: i16 = 1;
const BLUE_DYE: i16 = 2;
const ARMOR: i16 = 3;
const SCUTE: i16 = 4;
const RED_DYE: i16 = 5;
const LEAD: i16 = 6;
const EMPTY: i16 = 8;

const SETUP: &[&str] = &[
    "give @s minecraft:bone 2",
    "give @s minecraft:beef 4",
    "give @s minecraft:blue_dye 2",
    "give @s minecraft:wolf_armor",
    "give @s minecraft:armadillo_scute 2",
    "give @s minecraft:red_dye",
    "give @s minecraft:lead 2",
    "setblock ~8 ~-1 ~ minecraft:stone",
];

fn pack() -> Vec<String> {
    let owner = uuid_array(OPERATOR);
    vec![
        "summon wolf ~2 ~ ~ {NoAI:1b,UUID:[I;9,9,8,1],Silent:1b,anger_end_time:99999999L}".to_owned(),
        format!("summon wolf ~3 ~ ~2 {{NoAI:1b,UUID:[I;9,9,8,2],Silent:1b,Owner:{owner},Health:4f,Tags:[\"fed\"]}}"),
        format!("summon wolf ~3 ~ ~-2 {{NoAI:1b,UUID:[I;9,9,8,3],Owner:{owner},Tags:[\"dyed\"]}}"),
        format!("summon wolf ~4 ~ ~3 {{NoAI:1b,UUID:[I;9,9,8,4],Owner:{owner},Tags:[\"armored\"],variant:\"minecraft:ashen\"}}"),
        format!(
            "summon wolf ~4 ~ ~-3 {{NoAI:1b,UUID:[I;9,9,8,5],Owner:{owner},Sitting:1b,Tags:[\"repaired\"],equipment:{{body:{{id:\"minecraft:wolf_armor\",count:1,components:{{\"minecraft:damage\":40}}}}}}}}"
        ),
        format!("summon wolf ~5 ~ ~ {{NoAI:1b,UUID:[I;9,9,8,6],Silent:1b,Owner:{owner},Tags:[\"sitter\"],CollarColor:3b,sound_variant:\"minecraft:big\"}}"),
        "summon wolf ~5 ~ ~2 {NoAI:1b,UUID:[I;9,9,8,7],Silent:1b,Owner:[I;1,2,3,4],Tags:[\"stranger\"]}".to_owned(),
        format!("summon wolf ~5 ~ ~-2 {{NoAI:1b,Owner:{owner},Tags:[\"doomed\"],CustomName:\"Rex\",UUID:[I;9,9,9,1]}}"),
        r#"summon wolf ~7 ~ ~2 {NoAI:1b,Silent:1b,UUID:[I;9,9,9,2],Owner:"old owner",Tags:["named"]}"#.to_owned(),
        r#"summon wolf ~7 ~ ~-2 {NoAI:1b,Silent:1b,UUID:[I;9,9,9,3],Owner:"00000000-0000-0001-0000-000000000002",Tags:["spelled"]}"#.to_owned(),
        r#"summon horse ~8 ~ ~ {NoAI:1b,Silent:1b,UUID:[I;9,9,9,4],Tame:1b,Owner:"old owner",Tags:["steed"]}"#.to_owned(),
    ]
}

const BLOWS: &[&str] = &[
    "damage @e[tag=armored,limit=1] 5 minecraft:generic",
    "damage @e[tag=armored,limit=1] 3 minecraft:fall",
    "damage @e[tag=dyed,limit=1] 2 minecraft:generic",
    "damage @e[tag=dyed,limit=1] 1 minecraft:starve",
];
const KILLS: &[&str] = &["kill @e[tag=doomed,limit=1]"];
const LOOKS: &[&str] = &[
    "data get entity @e[tag=sitter,limit=1] Sitting",
    "data get entity @e[tag=sitter,limit=1] CollarColor",
    "data get entity @e[tag=dyed,limit=1] CollarColor",
    "data get entity @e[tag=dyed,limit=1] Health",
    "data get entity @e[tag=armored,limit=1] equipment",
    "data get entity @e[tag=repaired,limit=1] equipment",
    "data get entity @e[tag=fed,limit=1] Health",
    "data get entity @e[tag=stranger,limit=1] InLove",
    "data get entity @e[tag=fed,limit=1] Owner",
    "data get entity @e[tag=armored,limit=1] variant",
    "execute if entity @e[type=minecraft:wolf,nbt={leash:{}}]",
    "data get entity @e[tag=named,limit=1] Owner",
    "attribute @e[tag=named,limit=1] minecraft:max_health base get",
    "data get entity @e[tag=spelled,limit=1] Owner",
    "data get entity @e[tag=steed,limit=1] Owner",
    "data merge entity @e[tag=stranger,limit=1] {Owner:\"old owner\"}",
    "data get entity @e[tag=stranger,limit=1] Owner",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), "wolves", den)
}

fn den(party: &mut Party<'_>) {
    alone(party);
    commands(party, SETUP, SETTLE);
    let pack = pack();
    let pack: Vec<&str> = pack.iter().map(String::as_str).collect();
    let wolves = commands(party, &pack, SETTLE);
    freeze(party);
    party.step_for(
        OPERATOR,
        "offers a bone to an angry wolf",
        &[select(BONE), use_on(wolves[0])],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "feeds a hurt wolf",
        &[select(BEEF), use_on(wolves[1])],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "feeds a stranger's wolf",
        &[use_on(wolves[6])],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "dyes a collar blue",
        &[select(BLUE_DYE), use_on(wolves[2])],
        SETTLE,
    );
    party.step_for(OPERATOR, "dyes it blue again", &[use_on(wolves[2])], SETTLE);
    party.step_for(
        OPERATOR,
        "dyes another collar red",
        &[select(RED_DYE), use_on(wolves[1])],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "puts armor on a wolf",
        &[select(ARMOR), use_on(wolves[3])],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "repairs a sitting wolf's armor",
        &[select(SCUTE), use_on(wolves[4])],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "offers a scute to a standing wolf",
        &[use_on(wolves[3])],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "orders a wolf to sit",
        &[select(EMPTY), use_on(wolves[5])],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "taps a stranger's wolf",
        &[use_on(wolves[6])],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "offers a lead to an angry wolf",
        &[select(LEAD), use_on(wolves[0])],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "leashes a stranger's wolf",
        &[use_on(wolves[6])],
        SETTLE,
    );
    commands(party, BLOWS, SETTLE);
    commands(party, KILLS, DYING);
    commands(party, LOOKS, SETTLE);
}
