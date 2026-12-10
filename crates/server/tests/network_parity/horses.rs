use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play::{self, ClickInput, ContainerClick, PlayerAction};

use super::farm::{alone, commands, freeze};
use super::interaction::select;
use super::mobs::{sneak_on, use_on};
use super::party::{Party, compare_parties};
use super::players::{OPERATOR, uuid_array};

const SETTLE: Duration = Duration::from_millis(1500);
const ANY_ENTITY: i32 = 0;
const WHEAT: i16 = 0;
const SUGAR: i16 = 1;
const GOLDEN_CARROT: i16 = 2;
const STICK: i16 = 3;
const SADDLE: i16 = 4;
const ARMOR: i16 = 5;
const EMPTY: i16 = 8;
const JUMP_POWER: i32 = 60;
const SADDLE_GEAR: i16 = 0;
const ARMOR_GEAR: i16 = 1;
const HOTBAR_SADDLE: i16 = 35;
const HOTBAR_ARMOR: i16 = 36;
const MAIN_SLOT: i16 = 2;
const STOCK: &[&str] = &[
    "item replace entity @s hotbar.6 with minecraft:saddle",
    "item replace entity @s hotbar.7 with minecraft:diamond_horse_armor",
];
const GEAR_LOOKS: &[&str] = &[
    "data get entity @e[tag=tame,limit=1] equipment",
    "data get entity @e[tag=rider,limit=1] equipment",
];

const SETUP: &[&str] = &[
    "fill ~1 ~-1 ~-5 ~10 ~-1 ~5 minecraft:stone",
    "give @s minecraft:wheat 2",
    "give @s minecraft:sugar",
    "give @s minecraft:golden_carrot",
    "give @s minecraft:stick",
    "give @s minecraft:saddle",
    "give @s minecraft:iron_horse_armor",
];
const FIRST_STEP: &[&str] = &["tick step 20"];
const SYNC_STEP: &str = "tick step 3";
const LATER_STEP: &[&str] = &["tick step 40"];
const DISMOUNT: &[&str] = &["ride @s dismount"];
const WEIGHTLESS: &[&str] = &["attribute @s minecraft:gravity base set 0"];

fn stable() -> Vec<String> {
    let owner = uuid_array(OPERATOR);
    vec![
        "summon horse ~2 ~ ~1 {NoAI:1b,UUID:[I;7,7,1,1],Health:51f,Variant:769,Tags:[\"wild\"]}".to_owned(),
        format!("summon horse ~4 ~ ~3 {{NoAI:1b,UUID:[I;7,7,1,2],Tame:1b,Bred:1b,Temper:40,Owner:{owner},Tags:[\"tame\"]}}"),
        "summon horse ~4 ~ ~-3 {NoAI:1b,UUID:[I;7,7,1,3],Age:-24000,Tags:[\"foal\"]}".to_owned(),
        format!("summon horse ~7 ~ ~1 {{NoAI:1b,UUID:[I;7,7,1,4],Tame:1b,Owner:{owner},Variant:2,Tags:[\"rider\"]}}"),
        "summon horse ~8 ~ ~3 {NoAI:1b,UUID:[I;7,7,1,5],Silent:1b,EatingHaystack:1b,Temper:7,Tags:[\"grazer\"]}".to_owned(),
    ]
}

const LOOKS: &[&str] = &[
    "data get entity @e[tag=wild,limit=1] Temper",
    "data get entity @e[tag=wild,limit=1] Health",
    "data get entity @e[tag=wild,limit=1] Variant",
    "data get entity @e[tag=tame,limit=1] InLove",
    "data get entity @e[tag=tame,limit=1] Temper",
    "data get entity @e[tag=tame,limit=1] Owner",
    "data get entity @e[tag=tame,limit=1] Bred",
    "data get entity @e[tag=foal,limit=1] Age",
    "data get entity @e[tag=foal,limit=1] Temper",
    "data get entity @e[tag=rider,limit=1] equipment",
    "data get entity @e[tag=rider,limit=1] Tame",
    "data get entity @e[tag=grazer,limit=1] EatingHaystack",
];
const SPLASH: &[&str] = &[
    "execute at @s run setblock ~ ~-1 ~ minecraft:water",
    "execute at @s run setblock ~ ~-1 ~ minecraft:air",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), "horses", ranch)
}

fn ranch(party: &mut Party<'_>) {
    alone(party);
    commands(party, SETUP, SETTLE);
    freeze(party);
    let stable = stable();
    let (wild, others) = stable.split_first().expect("the stable has a wild horse");
    let mut horses = vec![0];
    for summon in others {
        horses.extend(commands(party, &[summon.as_str(), SYNC_STEP], SETTLE));
    }
    horses[0] = commands(party, &[wild.as_str()], SETTLE)[0];
    feed_wild(party, &horses);
    commands(party, &[SYNC_STEP], SETTLE);
    commands(party, FIRST_STEP, SETTLE);
    feed(party, &horses);
    ride(party, &horses);
    stable_inventory(party, &horses);
    commands(party, LATER_STEP, SETTLE);
    commands(party, LOOKS, SETTLE);
}

fn feed_wild(party: &mut Party<'_>, horses: &[i32]) {
    party.step_for(
        OPERATOR,
        "feeds a wild horse wheat",
        &[select(WHEAT), use_on(horses[0])],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "feeds it wheat again",
        &[use_on(horses[0])],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "offers it a stick",
        &[select(STICK), use_on(horses[0])],
        SETTLE,
    );
}

fn feed(party: &mut Party<'_>, horses: &[i32]) {
    party.step_for(
        OPERATOR,
        "feeds the foal sugar",
        &[select(SUGAR), use_on(horses[2])],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "feeds the tame horse a golden carrot",
        &[select(GOLDEN_CARROT), use_on(horses[1])],
        SETTLE,
    );
}

fn ride(party: &mut Party<'_>, horses: &[i32]) {
    party.step_for(
        OPERATOR,
        "saddles a tame horse",
        &[select(SADDLE), use_on(horses[3])],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "puts armor on it",
        &[select(ARMOR), use_on(horses[3])],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "mounts it",
        &[select(EMPTY), use_on(horses[3])],
        SETTLE,
    );
    let jump = play::player_command_with(ANY_ENTITY, PlayerAction::StartRidingJump, JUMP_POWER);
    party.step_for(OPERATOR, "jumps with it", &[jump], SETTLE);
    commands(party, DISMOUNT, SETTLE);
    party.step_for(
        OPERATOR,
        "mounts the wild horse",
        &[use_on(horses[0])],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "jumps without a saddle",
        &[play::player_command_with(
            ANY_ENTITY,
            PlayerAction::StartRidingJump,
            JUMP_POWER,
        )],
        SETTLE,
    );
    commands(party, DISMOUNT, SETTLE);
}

fn click(party: &mut Party<'_>, label: &str, (container, slot): (i32, i16), input: ClickInput) {
    let session = party.session(OPERATOR);
    session.transcript.container = container;
    let packet = play::container_click(&ContainerClick {
        container,
        state_id: session.transcript.state_id,
        slot,
        button: 0,
        input,
        changed: Vec::new(),
        carried: None,
    });
    party.step_for(OPERATOR, label, &[packet], SETTLE);
}

fn stable_inventory(party: &mut Party<'_>, horses: &[i32]) {
    commands(party, STOCK, SETTLE);
    party.step_for(
        OPERATOR,
        "opens the tame horse's inventory",
        &[sneak_on(horses[1])],
        SETTLE,
    );
    click(
        party,
        "shift-clicks the saddle on",
        (1, HOTBAR_SADDLE),
        ClickInput::QuickMove,
    );
    click(
        party,
        "picks up the armor",
        (1, HOTBAR_ARMOR),
        ClickInput::Pickup,
    );
    click(
        party,
        "puts the armor on",
        (1, ARMOR_GEAR),
        ClickInput::Pickup,
    );
    click(
        party,
        "shift-clicks the saddle off",
        (1, SADDLE_GEAR),
        ClickInput::QuickMove,
    );
    party.step_for(
        OPERATOR,
        "closes the inventory",
        &[play::container_close(1)],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "mounts the saddled horse",
        &[use_on(horses[3])],
        SETTLE,
    );
    let open = play::player_command_with(ANY_ENTITY, PlayerAction::OpenInventory, 0);
    party.step_for(
        OPERATOR,
        "opens the inventory while riding",
        &[open],
        SETTLE,
    );
    click(
        party,
        "takes the armor off",
        (2, ARMOR_GEAR),
        ClickInput::Pickup,
    );
    click(
        party,
        "drops it in the inventory",
        (2, MAIN_SLOT),
        ClickInput::Pickup,
    );
    party.step_for(
        OPERATOR,
        "closes it again",
        &[play::container_close(2)],
        SETTLE,
    );
    commands(party, SPLASH, SETTLE);
    commands(party, WEIGHTLESS, SETTLE);
    commands(party, DISMOUNT, SETTLE);
    commands(party, GEAR_LOOKS, SETTLE);
}
