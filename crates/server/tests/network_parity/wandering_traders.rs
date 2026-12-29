use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play;
use calcite_protocol::play::ClickInput::QuickMove;

use super::clicks::{click, container_clicks};
use super::farm::{alone, commands, freeze};
use super::mobs::use_on;
use super::party::{Party, compare_parties};
use super::players::OPERATOR;

const SETTLE: Duration = Duration::from_millis(1500);

const SETUP: &[&str] = &[
    "clear",
    "give @s minecraft:emerald 10",
    "give @s minecraft:villager_spawn_egg",
];
const SHOP: &str = r#"summon wandering_trader ~2 ~ ~1 {NoAI:1b,Silent:1b,attributes:[{id:"minecraft:movement_speed",base:0.7d}],UUID:[I;7,11,1,1],Rotation:[90f,0f],Offers:{Recipes:[{buy:{id:"minecraft:emerald",count:1},sell:{id:"minecraft:blue_dye",count:3},maxUses:12,xp:1,rewardExp:0b,priceMultiplier:0.05f}]},Tags:["shop"]}"#;
const ROLLED: &str = "summon wandering_trader ~2 ~ ~-1 {NoAI:1b,Silent:1b,attributes:[{id:\"minecraft:movement_speed\",base:0.7d}],UUID:[I;7,11,1,2],Rotation:[90f,0f],Tags:[\"rolled\"]}";
const CALM: &str = "summon wandering_trader ~6 ~ ~4 {NoAI:1b,Silent:1b,attributes:[{id:\"minecraft:movement_speed\",base:0.7d}],UUID:[I;7,11,1,3],Age:-500,wander_target:[I;10,-60,10],Tags:[\"calm\"]}";
const LEAVING: &[&str] = &[
    "summon wandering_trader ~6 ~ ~-6 {NoAI:1b,Silent:1b,attributes:[{id:\"minecraft:movement_speed\",base:0.7d}],UUID:[I;7,11,1,4],DespawnDelay:30,Tags:[\"leaving\"]}",
    "summon trader_llama ~9 ~ ~-6 {NoAI:1b,Silent:1b,attributes:[{id:\"minecraft:movement_speed\",base:0.17499999701976776d}],UUID:[I;7,11,2,1],leash:{UUID:[I;7,11,1,4]},Tags:[\"follower\"]}",
    "summon trader_llama ~9 ~ ~6 {NoAI:1b,Silent:1b,attributes:[{id:\"minecraft:movement_speed\",base:0.17499999701976776d}],UUID:[I;7,11,2,2],DespawnDelay:200,leash:{UUID:[I;7,11,1,3]},Tags:[\"steady\"]}",
];
const BUSY: &str = "summon wandering_trader ~-2 ~ ~0 {NoAI:1b,Silent:1b,attributes:[{id:\"minecraft:movement_speed\",base:0.7d}],UUID:[I;7,11,1,5],DespawnDelay:30,Rotation:[-90f,0f],Tags:[\"busy\"]}";
const SYNC_STEP: &[&str] = &["tick step 3"];
const LATER_STEP: &[&str] = &["tick step 40"];
const LOOKS: &[&str] = &[
    "data get entity @e[tag=shop,limit=1] Offers",
    "data get entity @e[tag=shop,limit=1] DespawnDelay",
    "data get entity @e[tag=rolled,limit=1] Offers",
    "data get entity @e[tag=rolled,limit=1] Inventory",
    "data get entity @e[tag=calm,limit=1] Age",
    "data get entity @e[tag=calm,limit=1] wander_target",
    "data get entity @e[tag=steady,limit=1] DespawnDelay",
    "execute if entity @e[tag=leaving]",
    "execute if entity @e[tag=follower]",
    "data get entity @e[tag=busy,limit=1] DespawnDelay",
    "data get entity @s Inventory",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), "wandering-traders", market)
}

fn close(party: &mut Party<'_>, label: &str) {
    let container = party.session(OPERATOR).transcript.container;
    party.step_for(OPERATOR, label, &[play::container_close(container)], SETTLE);
}

fn market(party: &mut Party<'_>) {
    alone(party);
    party.confirm_teleports(OPERATOR);
    commands(party, SETUP, SETTLE);
    freeze(party);
    let shop = commands(party, &[SHOP], SETTLE);
    party.step_for(
        OPERATOR,
        "uses a villager egg on the trader",
        &[play::set_carried_item(1), use_on(shop[0])],
        SETTLE,
    );
    party.step_for(
        OPERATOR,
        "opens the trader's offers",
        &[play::set_carried_item(0), use_on(shop[0])],
        SETTLE,
    );
    party.step_for(OPERATOR, "picks the dye", &[play::select_trade(0)], SETTLE);
    container_clicks(
        party.session(OPERATOR),
        &[click("shifts the dye out", 2, 0, QuickMove, &[], "")],
    );
    close(party, "closes the trader's offers");
    let rolled = commands(party, &[ROLLED], SETTLE);
    party.step_for(
        OPERATOR,
        "opens a fresh trader's offers",
        &[use_on(rolled[0])],
        SETTLE,
    );
    close(party, "closes the fresh offers");
    commands(party, &[CALM], SETTLE);
    commands(party, LEAVING, SETTLE);
    let busy = commands(party, &[BUSY], SETTLE);
    commands(party, SYNC_STEP, SETTLE);
    party.step_for(
        OPERATOR,
        "keeps a leaving trader busy",
        &[use_on(busy[0])],
        SETTLE,
    );
    commands(party, LATER_STEP, SETTLE);
    close(party, "lets the busy trader go");
    commands(party, SYNC_STEP, SETTLE);
    commands(party, LOOKS, SETTLE);
}
