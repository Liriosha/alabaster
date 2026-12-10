use std::net::SocketAddr;
use std::time::Duration;

use calcite_data::Direction;

use super::commands::{step_ticks_in_phase, synced_command};
use super::farm::{alone, commands, freeze};
use super::interaction::{MAIN_HAND, Sequence};
use super::mobs::use_on;
use super::party::{Party, compare_parties};
use super::players::OPERATOR;

const SETTLE: Duration = Duration::from_millis(1500);
const JUKEBOX: [i32; 3] = [-2, -60, -1];
const TOP: [f32; 3] = [0.5, 1.0, 0.5];
const LISTENING_TICKS: u64 = 12;
const PLACED: &[&str] = &[
    "tp @s 0.5 -60 0.5 0 0",
    "fill 10 -61 -1 12 -59 1 minecraft:stone hollow",
    "setblock -2 -61 -1 minecraft:stone",
    "setblock -2 -60 -1 minecraft:jukebox",
];
const HOLDING_TICKS: u64 = 2;
const HOLDER: &str = r#"summon allay 6.5 -60 -3.5 {NoAI:1b,Silent:1b,UUID:[I;7,7,7,7],Tags:["holder"],Rotation:[0f,0f],listener:{event:{game_event:"minecraft:step",distance:2f,pos:[6.5d,-60d,-1.5d]},event_delay:3},equipment:{mainhand:{id:"minecraft:potion",count:1,components:{"minecraft:potion_contents":{potion:"minecraft:water"}}}}}"#;
const UNHEARD: &[&str] = &[
    "data modify storage sharp:allays unheard set from entity @e[tag=holder,limit=1] listener",
    "data get storage sharp:allays unheard",
];
const SWAPS: &[&str] = &[
    r#"item replace entity @e[tag=holder] weapon.mainhand with minecraft:potion[potion_contents={potion:"minecraft:water"},custom_name="Flask"] 3"#,
    r#"item replace entity @e[tag=holder] weapon.mainhand with minecraft:potion[potion_contents={potion:"minecraft:awkward"}] 3"#,
    "item replace entity @e[tag=holder] weapon.mainhand with minecraft:stick 2",
    r#"item replace entity @e[tag=holder] weapon.mainhand with minecraft:stick[enchantments={"minecraft:sharpness":2}] 5"#,
    "item replace entity @e[tag=holder] weapon.offhand with minecraft:stick 5",
    "item replace entity @e[tag=holder] weapon.mainhand with minecraft:air",
];
const HELD: &[&str] = &[
    "data modify storage sharp:allays held set from entity @e[tag=holder,limit=1] equipment",
    "data get storage sharp:allays held",
];
const LISTENER: &str = r#"summon allay 11.5 -60 0.5 {Tags:["listener"],Silent:1b,Rotation:[90f,0f],home_pos:[I;11,-60,0],home_radius:1}"#;
const NOTE: &[&str] = &[
    "setblock 8 -60 0 minecraft:note_block",
    "setblock 8 -60 1 minecraft:redstone_block",
];
const HEARD: &[&str] = &[
    "data modify storage sharp:allays heard set from entity @e[tag=listener,limit=1] Brain.memories",
    "data modify storage sharp:allays listener set from entity @e[tag=listener,limit=1] listener",
    "data get storage sharp:allays heard",
    "data get storage sharp:allays listener",
    "execute if entity @e[tag=listener,nbt={CanPickUpLoot:0b,DuplicationCooldown:0L,Inventory:[]}]",
];
const FLOCK: &[&str] = &[
    r#"summon allay 2.5 -60 0.5 {NoAI:1b,Tags:["giver"],Rotation:[0f,0f]}"#,
    r#"summon allay 0.5 -60 2.5 {NoAI:1b,Tags:["carrier"],Rotation:[0f,0f],DuplicationCooldown:40,Inventory:[{id:"minecraft:cookie",count:3}],equipment:{mainhand:{id:"minecraft:cookie",count:1}}}"#,
    r#"summon allay 4.5 -60 4.5 {NoAI:1b,Tags:["hoarder"],Rotation:[0f,0f],Inventory:[{id:"minecraft:diamond",count:2}],equipment:{mainhand:{id:"minecraft:diamond",count:1}}}"#,
    r#"summon allay -1.5 -60 1.5 {Tags:["dancer"],Silent:1b,Rotation:[0f,0f]}"#,
];
const COOKIES: &[&str] = &["item replace entity @s weapon.mainhand with minecraft:cookie 4"];
const HURTS: &[&str] = &[
    "damage @e[tag=giver,limit=1] 2 minecraft:magic by @s",
    "damage @e[tag=carrier,limit=1] 2 minecraft:magic by @s",
];
const EMPTY_HAND: &[&str] = &["item replace entity @s weapon.mainhand with minecraft:air"];
const DISC: &[&str] = &["item replace entity @s weapon.mainhand with minecraft:music_disc_cat"];
const SHARDS: &[&str] = &["item replace entity @s weapon.mainhand with minecraft:amethyst_shard 2"];
const KILL: &[&str] = &["kill @e[tag=hoarder]"];
const RECORDS: &[&str] = &[
    "data modify storage sharp:allays giver set from entity @e[tag=giver,limit=1] Brain.memories",
    "data get storage sharp:allays giver",
    "execute if entity @e[tag=giver,nbt={Health:20.0f}]",
    "execute if entity @e[tag=carrier,nbt={Health:18.0f,DuplicationCooldown:40L,Inventory:[]}]",
    "data modify storage sharp:allays dancer set from entity @e[tag=dancer,limit=1] Brain.memories",
    "data get storage sharp:allays dancer",
    "execute if entity @e[tag=dancer,nbt={DuplicationCooldown:6000L}]",
    "execute if entity @e[type=allay,tag=!dancer,tag=!giver,tag=!carrier,tag=!listener,tag=!hoarder,nbt={DuplicationCooldown:6000L,PersistenceRequired:1b}]",
    "data get entity @s Inventory",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), "allays", flock)
}

fn flock(party: &mut Party<'_>) {
    let operator = Sequence::default();
    alone(party);
    party.confirm_teleports(OPERATOR);
    freeze(party);
    commands(party, PLACED, SETTLE);
    let held = synced_command(party.session(OPERATOR), HOLDER, SETTLE);
    commands(party, UNHEARD, SETTLE);
    for swap in SWAPS {
        step_ticks_in_phase(party.session(OPERATOR), held, HOLDING_TICKS);
        commands(party, &[*swap], SETTLE);
        commands(party, HELD, SETTLE);
    }
    step_ticks_in_phase(party.session(OPERATOR), held, HOLDING_TICKS);
    let summoned = synced_command(party.session(OPERATOR), LISTENER, SETTLE);
    commands(party, NOTE, SETTLE);
    step_ticks_in_phase(party.session(OPERATOR), summoned, LISTENING_TICKS);
    commands(party, HEARD, SETTLE);
    let allays = commands(party, FLOCK, SETTLE);
    let [giver, carrier, _, dancer] = allays[..] else {
        panic!("four allays were summoned");
    };
    commands(party, COOKIES, SETTLE);
    party.step_for(
        OPERATOR,
        "gives an allay a cookie",
        &[use_on(giver)],
        SETTLE,
    );
    commands(party, HURTS, SETTLE);
    commands(party, EMPTY_HAND, SETTLE);
    party.step_for(OPERATOR, "takes the cookie back", &[use_on(giver)], SETTLE);
    party.step_for(
        OPERATOR,
        "takes a carrier's cookie and its stock",
        &[use_on(carrier)],
        SETTLE,
    );
    commands(party, DISC, SETTLE);
    party.step_for(
        OPERATOR,
        "plays a disc by the dancer",
        &[operator.click(MAIN_HAND, JUKEBOX, Direction::Up, TOP)],
        SETTLE,
    );
    commands(party, SHARDS, SETTLE);
    party.mask_mob_heads(true);
    party.step_for(
        OPERATOR,
        "duplicates the dancing allay",
        &[use_on(dancer)],
        SETTLE,
    );
    party.mask_mob_heads(false);
    party.step_for(
        OPERATOR,
        "hands the cooling dancer a shard",
        &[use_on(dancer)],
        SETTLE,
    );
    commands(party, EMPTY_HAND, SETTLE);
    party.step_for(
        OPERATOR,
        "takes the disc out",
        &[operator.click(MAIN_HAND, JUKEBOX, Direction::Up, TOP)],
        SETTLE,
    );
    commands(party, KILL, SETTLE);
    commands(party, RECORDS, SETTLE);
}
