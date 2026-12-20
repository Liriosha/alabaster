use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play::{self, ActionRequest, ItemAction};

use super::farm::{alone, commands, freeze};
use super::interaction::select;
use super::party::{Party, compare_parties};
use super::players::OPERATOR;

pub const GROUP: &str = "offerings";
const SETTLE: Duration = Duration::from_millis(1000);
const LANDED: Duration = Duration::from_millis(4000);
const GOLD: i16 = 0;
const TNT: i16 = 1;

const SETUP: &[&str] = &[
    "tp @s 0.5 -60 0.5 0 0",
    "gamemode survival",
    "item replace entity @s hotbar.0 with minecraft:gold_ingot 2",
    "item replace entity @s hotbar.1 with minecraft:tnt 2",
];
const PIGLIN: &[&str] = &[
    "summon piglin 0.5 -60 2.5 {PersistenceRequired:1b,IsImmuneToZombification:1b,UUID:[I;9,9,84,1],Tags:[\"shiny\"]}",
    "tick step 3",
];
const CUBE: &[&str] = &[
    "summon sulfur_cube 0.5 -60 2.5 {NoAI:1b,Size:1,UUID:[I;9,9,84,2],Tags:[\"cube\"]}",
    "tick step 3",
];
const LAND: &[&str] = &["tick step 60"];
const PIGLIN_LOOKS: &[&str] = &[
    "data get entity @e[tag=shiny,limit=1] equipment",
    "execute if entity @s[advancements={minecraft:nether/distract_piglin=true}]",
    "execute if entity @e[type=item]",
    "kill @e[tag=shiny]",
    "kill @e[type=item]",
];
const CUBE_LOOKS: &[&str] = &[
    "data get entity @e[tag=cube,limit=1] equipment",
    "execute if entity @s[advancements={minecraft:husbandry/uh_oh=true}]",
    "execute if entity @e[type=item]",
];
const DONE: &[&str] = &[
    "item replace entity @e[tag=cube] armor.body with minecraft:air",
    "kill @e[type=!player]",
    "clear @s",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), GROUP, offer)
}

fn drop_one() -> Vec<u8> {
    play::player_action(&ActionRequest {
        action: ItemAction::DropItem,
        position: 0,
        direction: 0,
        sequence: 0,
    })
}

fn offer(party: &mut Party<'_>) {
    alone(party);
    party.confirm_teleports(OPERATOR);
    commands(party, SETUP, SETTLE);
    freeze(party);
    commands(party, PIGLIN, SETTLE);
    party.step_for(
        OPERATOR,
        "drops gold for a piglin",
        &[select(GOLD), drop_one()],
        SETTLE,
    );
    commands(party, LAND, LANDED);
    commands(party, PIGLIN_LOOKS, SETTLE);
    commands(party, CUBE, SETTLE);
    party.step_for(
        OPERATOR,
        "drops tnt for a sulfur cube",
        &[select(TNT), drop_one()],
        SETTLE,
    );
    commands(party, LAND, LANDED);
    commands(party, CUBE_LOOKS, SETTLE);
    commands(party, DONE, SETTLE);
}
