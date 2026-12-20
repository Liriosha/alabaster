use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play::{self, ClickInput, ContainerClick};

use super::farm::{alone, commands, freeze};
use super::interaction::select;
use super::mobs::{sneak_on, use_on};
use super::party::{Party, compare_parties};
use super::players::{OPERATOR, uuid_array};

const SETTLE: Duration = Duration::from_millis(1500);
const CHEST: i16 = 0;
const WHEAT: i16 = 1;
const STORED_APPLES: i16 = 4;
const FIRST_HOTBAR: i16 = 44;
const CONTAINER: i32 = 1;

const SETUP: &[&str] = &[
    "fill ~1 ~-1 ~-5 ~10 ~-1 ~5 minecraft:stone",
    "give @s minecraft:chest",
    "give @s minecraft:wheat",
];
const FIRST_STEP: &[&str] = &["tick step 20"];
const SYNC_STEP: &str = "tick step 3";
const LATER_STEP: &[&str] = &["tick step 40"];
const SLOTS: &[&str] = &[
    "item replace entity @e[tag=mule,limit=1] horse.chest with minecraft:chest",
    "item replace entity @e[tag=mule,limit=1] horse.3 with minecraft:stick 3",
    "item replace entity @e[tag=packed,limit=1] horse.chest with minecraft:air",
    "item replace entity @e[tag=wild,limit=1] horse.chest with minecraft:stick",
];
const LOOKS: &[&str] = &[
    "data get entity @e[tag=wild,limit=1] Temper",
    "data get entity @e[tag=tame,limit=1] ChestedHorse",
    "data get entity @e[tag=tame,limit=1] Items",
    "data get entity @e[tag=packed,limit=1] ChestedHorse",
    "data get entity @e[tag=packed,limit=1] Items",
    "data get entity @e[tag=mule,limit=1] ChestedHorse",
    "data get entity @e[tag=mule,limit=1] Items",
    "data get entity @e[tag=wild,limit=1] ChestedHorse",
    "data get entity @e[tag=foal,limit=1] Age",
];

fn stable() -> Vec<String> {
    let owner = uuid_array(OPERATOR);
    vec![
        "summon donkey ~3 ~ ~ {NoAI:1b,Silent:1b,UUID:[I;7,8,1,1],Tags:[\"wild\"]}".to_owned(),
        format!(
            "summon donkey ~4 ~ ~3 {{NoAI:1b,Silent:1b,UUID:[I;7,8,1,2],Tame:1b,Owner:{owner},Tags:[\"tame\"]}}"
        ),
        format!(
            "summon donkey ~4 ~ ~-3 {{NoAI:1b,Silent:1b,UUID:[I;7,8,1,3],Tame:1b,Owner:{owner},ChestedHorse:1b,Items:[{{Slot:2b,id:\"minecraft:apple\",count:5}},{{Slot:14b,id:\"minecraft:carrot\",count:2}}],Tags:[\"packed\"]}}"
        ),
        format!(
            "summon mule ~7 ~ ~ {{NoAI:1b,Silent:1b,UUID:[I;7,8,1,4],Tame:1b,Owner:{owner},Tags:[\"mule\"]}}"
        ),
        "summon donkey ~8 ~ ~3 {NoAI:1b,Silent:1b,UUID:[I;7,8,1,5],Age:-24000,Tags:[\"foal\"]}"
            .to_owned(),
    ]
}

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), "donkeys", corral)
}

fn click(party: &mut Party<'_>, label: &str, slot: i16) {
    let session = party.session(OPERATOR);
    session.transcript.container = CONTAINER;
    let packet = play::container_click(&ContainerClick {
        container: CONTAINER,
        state_id: session.transcript.state_id,
        slot,
        button: 0,
        input: ClickInput::Pickup,
        changed: Vec::new(),
        carried: None,
    });
    party.step_for(OPERATOR, label, &[packet], SETTLE);
}

fn corral(party: &mut Party<'_>) {
    alone(party);
    commands(party, SETUP, SETTLE);
    freeze(party);
    let mut donkeys = Vec::new();
    for summon in stable() {
        donkeys.extend(commands(party, &[summon.as_str(), SYNC_STEP], SETTLE));
    }
    commands(party, FIRST_STEP, SETTLE);
    party.step_for(
        OPERATOR,
        "offers the wild donkey a chest",
        &[select(CHEST), use_on(donkeys[0])],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "puts a chest on the tame donkey",
        &[use_on(donkeys[1])],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "feeds the foal wheat",
        &[select(WHEAT), use_on(donkeys[4])],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "opens the packed donkey",
        &[sneak_on(donkeys[2])],
        SETTLE,
    );
    click(party, "takes the apples", STORED_APPLES);
    click(party, "puts them in the hotbar", FIRST_HOTBAR);
    party.step_for(
        OPERATOR,
        "closes the chest",
        &[play::container_close(CONTAINER)],
        SETTLE,
    );
    commands(party, SLOTS, SETTLE);
    commands(party, LATER_STEP, SETTLE);
    commands(party, LOOKS, SETTLE);
}
