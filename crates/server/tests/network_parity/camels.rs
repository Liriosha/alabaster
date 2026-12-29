use std::net::SocketAddr;
use std::time::Duration;

use calcite_data::entity_data_ids::CAMEL_LAST_POSE_CHANGE_TICK;
use calcite_protocol::play::{self, PlayerAction};

use super::farm::{alone, commands, freeze};
use super::interaction::select;
use super::mobs::{sneak_on, use_on};
use super::party::{Party, compare_parties};
use super::players::OPERATOR;

pub const GROUP: &str = "camels";

const SETTLE: Duration = Duration::from_millis(1500);
const ANY_ENTITY: i32 = 0;
const CACTUS: i16 = 0;
const RABBIT_FOOT: i16 = 1;
const STICK: i16 = 2;
const SADDLE: i16 = 3;
const LEAD: i16 = 4;
const EMPTY: i16 = 8;
const JUMP_POWER: i32 = 60;
const STANDER: usize = 0;
const SITTER: usize = 1;
const CALF: usize = 2;
const HUSK: usize = 3;
const JOCKEY: usize = 5;

const SETUP: &[&str] = &[
    "fill ~-10 ~-1 ~-10 ~10 ~-1 ~10 minecraft:stone",
    "give @s minecraft:cactus 6",
    "give @s minecraft:rabbit_foot 3",
    "give @s minecraft:stick",
    "give @s minecraft:saddle",
    "give @s minecraft:lead 2",
];
const HERD: &[&str] = &[
    "summon camel ~3 ~ ~ {NoAI:1b,UUID:[I;7,15,1,1],Tags:[\"stander\"]}",
    "summon camel ~3 ~ ~3 {NoAI:1b,Silent:1b,UUID:[I;7,15,1,2],LastPoseTick:-1L,Tags:[\"sitter\"]}",
    "summon camel ~3 ~ ~-3 {NoAI:1b,Silent:1b,UUID:[I;7,15,1,3],Age:-24000,Tags:[\"calf\"]}",
    "summon camel_husk ~-3 ~ ~ {NoAI:1b,UUID:[I;7,15,1,4],Tags:[\"husk\"]}",
    "summon camel ~-3 ~ ~3 {NoAI:1b,Silent:1b,UUID:[I;7,15,1,5],Age:-24000,LastPoseTick:-1L,Tags:[\"rester\"]}",
    "summon camel_husk ~-3 ~ ~-3 {NoAI:1b,Silent:1b,UUID:[I;7,15,1,6],Rotation:[90f,0f],Tags:[\"jockey\"],Passengers:[{id:\"minecraft:husk\",NoAI:1b,Silent:1b,UUID:[I;7,15,1,7]}]}",
];
const HURT_CAMEL: &str =
    "summon camel ~ ~ ~-4 {NoAI:1b,UUID:[I;7,15,1,9],Health:28f,Tags:[\"hurt\"]}";
const HURT_HUSK: &str =
    "summon camel_husk ~ ~ ~4 {NoAI:1b,UUID:[I;7,15,1,10],Health:30f,Tags:[\"sore\"]}";
const FIRST_STEP: &[&str] = &["tick step 20"];
const SYNC_STEP: &str = "tick step 3";
const DASH_STEP: &[&str] = &["tick step 60"];
const LATER_STEP: &[&str] = &["tick step 40"];
const SEAT: &[&str] = &["data get entity @s Pos"];
const DISMOUNT: &[&str] = &["ride @s dismount"];
const SIZES: &[&str] = &[
    "execute at @e[tag=stander,limit=1] positioned ~ ~2.37 ~ if entity @e[tag=stander,dx=0,dy=0,dz=0]",
    "execute at @e[tag=stander,limit=1] positioned ~ ~2.38 ~ if entity @e[tag=stander,dx=0,dy=0,dz=0]",
    "execute at @e[tag=stander,limit=1] positioned ~0.84 ~ ~ if entity @e[tag=stander,dx=0,dy=0,dz=0]",
    "execute at @e[tag=stander,limit=1] positioned ~0.86 ~ ~ if entity @e[tag=stander,dx=0,dy=0,dz=0]",
    "execute at @e[tag=sitter,limit=1] positioned ~ ~0.94 ~ if entity @e[tag=sitter,dx=0,dy=0,dz=0]",
    "execute at @e[tag=sitter,limit=1] positioned ~ ~0.95 ~ if entity @e[tag=sitter,dx=0,dy=0,dz=0]",
    "execute at @e[tag=calf,limit=1] positioned ~ ~1.39 ~ if entity @e[tag=calf,dx=0,dy=0,dz=0]",
    "execute at @e[tag=calf,limit=1] positioned ~ ~1.41 ~ if entity @e[tag=calf,dx=0,dy=0,dz=0]",
    "execute at @e[tag=calf,limit=1] positioned ~0.47 ~ ~ if entity @e[tag=calf,dx=0,dy=0,dz=0]",
    "execute at @e[tag=calf,limit=1] positioned ~0.48 ~ ~ if entity @e[tag=calf,dx=0,dy=0,dz=0]",
    "execute at @e[tag=rester,limit=1] positioned ~ ~0.42 ~ if entity @e[tag=rester,dx=0,dy=0,dz=0]",
    "execute at @e[tag=rester,limit=1] positioned ~ ~0.43 ~ if entity @e[tag=rester,dx=0,dy=0,dz=0]",
    "execute at @e[tag=husk,limit=1] positioned ~ ~2.37 ~ if entity @e[tag=husk,dx=0,dy=0,dz=0]",
    "data get entity @e[tag=stander,limit=1] LastPoseTick",
    "data get entity @e[tag=sitter,limit=1] LastPoseTick",
    "data get entity @e[tag=stander,limit=1] Tame",
    "data get entity @e[tag=husk,limit=1] Tame",
];
const POOL: &[&str] = &[
    "execute at @e[tag=stander,limit=1] run fill ~3 ~-1 ~-1 ~5 ~-1 ~1 minecraft:water",
    "execute at @e[tag=stander,limit=1] run summon camel ~4 ~-1 ~ {NoAI:1b,Silent:1b,UUID:[I;7,15,1,8],LastPoseTick:-1L,Tags:[\"bather\"]}",
    "damage @e[tag=sitter,limit=1] 1 minecraft:generic",
    "data get entity @e[tag=sitter,limit=1] Health",
    "data merge entity @e[tag=sitter,limit=1] {Health:32f}",
    "tick step 3",
];
const RISEN: &[&str] = &[
    "execute at @e[tag=sitter,limit=1] positioned ~ ~2.37 ~ if entity @e[tag=sitter,dx=0,dy=0,dz=0]",
    "execute at @e[tag=bather,limit=1] positioned ~ ~2.37 ~ if entity @e[tag=bather,dx=0,dy=0,dz=0]",
];
const SLAIN: &[&str] = &[
    "kill @e[tag=sitter]",
    "kill @e[tag=bather]",
    "tick step 25",
    "execute at @e[tag=stander,limit=1] run setblock ~4 ~5 ~-1 minecraft:stone",
    "execute at @e[tag=stander,limit=1] run setblock ~4 ~5 ~-1 minecraft:air",
    "execute at @e[tag=stander,limit=1] run setblock ~4 ~5 ~1 minecraft:stone",
    "execute at @e[tag=stander,limit=1] run setblock ~4 ~5 ~1 minecraft:air",
];
const SAT_DOWN: &[&str] = &[
    "data merge entity @e[tag=calf,limit=1] {LastPoseTick:-5L}",
    "data get entity @e[tag=calf,limit=1] LastPoseTick",
    "execute at @e[tag=calf,limit=1] positioned ~ ~0.42 ~ if entity @e[tag=calf,dx=0,dy=0,dz=0]",
    "execute at @e[tag=calf,limit=1] positioned ~ ~0.43 ~ if entity @e[tag=calf,dx=0,dy=0,dz=0]",
    "data merge entity @e[tag=rester,limit=1] {LastPoseTick:7L}",
    "execute at @e[tag=rester,limit=1] positioned ~ ~1.39 ~ if entity @e[tag=rester,dx=0,dy=0,dz=0]",
];
const COOLED: &[&str] = &[
    "data get entity @e[tag=stander,limit=1] InLove",
    "data merge entity @e[tag=stander,limit=1] {InLove:0}",
];
const LOOKS: &[&str] = &[
    "data get entity @e[tag=stander,limit=1] Health",
    "data get entity @e[tag=stander,limit=1] InLove",
    "data get entity @e[tag=stander,limit=1] equipment",
    "data get entity @e[tag=stander,limit=1] PersistenceRequired",
    "data get entity @e[tag=calf,limit=1] Age",
    "data get entity @e[tag=calf,limit=1] InLove",
    "data get entity @e[tag=husk,limit=1] InLove",
    "data get entity @e[tag=hurt,limit=1] Health",
    "data get entity @e[tag=hurt,limit=1] InLove",
    "data get entity @e[tag=sore,limit=1] Health",
    "data get entity @e[tag=sore,limit=1] InLove",
    "data get entity @e[tag=husk,limit=1] PersistenceRequired",
    "data get entity @e[tag=jockey,limit=1] PersistenceRequired",
    "data get entity @e[tag=jockey,limit=1] leash",
    "data get entity @e[tag=jockey,limit=1] Passengers[0].id",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), GROUP, caravan)
}

fn caravan(party: &mut Party<'_>) {
    alone(party);
    commands(party, SETUP, SETTLE);
    freeze(party);
    let mut camels = Vec::new();
    for summon in HERD {
        camels.extend(commands(party, &[summon, SYNC_STEP], SETTLE));
    }
    commands(party, FIRST_STEP, SETTLE);
    commands(party, SIZES, SETTLE);
    heal(party);
    feed(party, &camels);
    ride(party, &camels);
    husks(party, &camels);
    rise(party);
    commands(party, SAT_DOWN, SETTLE);
    commands(party, LATER_STEP, SETTLE);
    commands(party, LOOKS, SETTLE);
}

fn heal(party: &mut Party<'_>) {
    let hurt = commands(party, &[HURT_CAMEL], SETTLE)[0];
    party.step_for(
        OPERATOR,
        "feeds the hurt camel a cactus",
        &[select(CACTUS), use_on(hurt)],
        SETTLE,
    );
    party.step_for(OPERATOR, "feeds it another", &[use_on(hurt)], SETTLE);
    commands(party, &[SYNC_STEP], SETTLE);
    let sore = commands(party, &[HURT_HUSK], SETTLE)[0];
    party.step_for(
        OPERATOR,
        "feeds the hurt camel husk a rabbit foot",
        &[select(RABBIT_FOOT), use_on(sore)],
        SETTLE,
    );
    commands(party, &[SYNC_STEP], SETTLE);
}

fn feed(party: &mut Party<'_>, camels: &[i32]) {
    party.step_for(
        OPERATOR,
        "feeds the healthy camel a cactus",
        &[select(CACTUS), use_on(camels[STANDER])],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "offers it another",
        &[use_on(camels[STANDER])],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "feeds the calf a cactus",
        &[use_on(camels[CALF])],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "offers the calf an empty hand",
        &[select(EMPTY), use_on(camels[CALF])],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "offers the calf a saddle",
        &[select(SADDLE), use_on(camels[CALF])],
        SETTLE,
    );
    commands(party, COOLED, SETTLE);
}

fn jump() -> Vec<u8> {
    play::player_command_with(ANY_ENTITY, PlayerAction::StartRidingJump, JUMP_POWER)
}

fn ride(party: &mut Party<'_>, camels: &[i32]) {
    party.step_for(
        OPERATOR,
        "mounts the bare camel with a stick",
        &[select(STICK), use_on(camels[STANDER])],
        SETTLE,
    );
    commands(party, SEAT, SETTLE);
    party.step_for(
        OPERATOR,
        "tries to dash without a saddle",
        &[jump()],
        SETTLE,
    );
    commands(party, DISMOUNT, SETTLE);
    party.step_for(
        OPERATOR,
        "saddles the camel",
        &[select(SADDLE), use_on(camels[STANDER])],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "mounts it",
        &[select(EMPTY), use_on(camels[STANDER])],
        SETTLE,
    );
    party.step_for(OPERATOR, "dashes", &[jump()], SETTLE);
    party.step_for(OPERATOR, "dashes again at once", &[jump()], SETTLE);
    commands(party, DASH_STEP, SETTLE);
    commands(party, DISMOUNT, SETTLE);
    party.step_for(
        OPERATOR,
        "opens the camel's inventory",
        &[sneak_on(camels[STANDER])],
        SETTLE,
    );
    party.step_for(OPERATOR, "closes it", &[play::container_close(1)], SETTLE);
    party.step_for(
        OPERATOR,
        "mounts the sitting camel",
        &[use_on(camels[SITTER])],
        SETTLE,
    );
    commands(party, SEAT, SETTLE);
    commands(party, DISMOUNT, SETTLE);
}

fn husks(party: &mut Party<'_>, camels: &[i32]) {
    party.step_for(
        OPERATOR,
        "offers the camel husk a cactus",
        &[select(CACTUS), use_on(camels[HUSK])],
        SETTLE,
    );
    commands(party, DISMOUNT, SETTLE);
    party.step_for(
        OPERATOR,
        "offers it a rabbit foot",
        &[select(RABBIT_FOOT), use_on(camels[HUSK])],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "leashes the ridden camel husk",
        &[select(LEAD), use_on(camels[JOCKEY])],
        SETTLE,
    );
    commands(party, SEAT, SETTLE);
    commands(party, DISMOUNT, SETTLE);
}

fn rise(party: &mut Party<'_>) {
    party.session(OPERATOR).transcript.masked_data = Some(CAMEL_LAST_POSE_CHANGE_TICK);
    commands(party, POOL, SETTLE);
    commands(party, RISEN, SETTLE);
    commands(party, SLAIN, SETTLE);
    party.session(OPERATOR).transcript.masked_data = None;
}
