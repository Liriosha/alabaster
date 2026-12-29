use std::net::SocketAddr;

use calcite_protocol::play;

use super::combat::{MEDIC, OPERATOR_STOPS, WATCHER_STOPS, command, creep};
use super::commands::suggest;
use super::party::{Party, compare_parties};
use super::players::OPERATOR;
use super::sight::short_view;

const WATCHED_COMMANDS: &[&str] = &[
    "item replace entity Operator weapon.mainhand with diamond_sword",
    "enchant @a mending",
    "item replace entity Medic weapon.mainhand with diamond_pickaxe[!enchantments]",
    "enchant @a efficiency 3",
    "item replace entity Medic weapon.mainhand with shears",
    "item replace entity Operator weapon.mainhand with shears",
    "enchant @a unbreaking 3",
    "enchant @a unbreaking 3",
    "item replace entity Operator weapon.mainhand with iron_pickaxe",
    "enchant Operator efficiency 5",
    "enchant @a[limit=1] efficiency",
    "item replace entity Medic weapon.mainhand with air",
    "item replace entity Operator weapon.mainhand with shears",
    "enchant @a mending",
];
const ANSWERED_ELSEWHERE: &str = "execute as Medic run enchant @s sharpness";
const ALONE_COMMANDS: &[&str] = &[
    "item replace entity Operator weapon.mainhand with air",
    "enchant Operator sharpness",
    "item replace entity Operator weapon.mainhand with diamond_sword",
    "enchant Operator sharpness 6",
    "enchant Operator minecraft:unknown",
    "enchant Operator sharpness -1",
    "enchant Operator sharpness 2 extra",
    "enchant Nobody sharpness",
    "enchant Operator sharpness 0",
    "enchant Operator sharpness 2",
    "enchant Operator sharpness 4",
    "enchant Operator smite",
    "enchant Operator protection",
    "item replace entity Operator weapon.mainhand with compass",
    "enchant Operator vanishing_curse",
    "enchant Operator binding_curse",
    "item replace entity Operator weapon.mainhand with enchanted_book",
    "enchant Operator mending",
    "item replace entity Operator weapon.mainhand with diamond_sword[custom_name='Blade']",
    "enchant Operator fire_aspect 2",
    "item replace entity Operator weapon.mainhand with air",
    "enchant @a sharpness",
];
const ENCHANT_SUGGESTIONS: &[&str] = &[
    "/enchant ",
    "/enchant Operator ",
    "/enchant Operator sharp",
    "/enchant Operator minecraft:s",
    "/enchant Operator sharpness ",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), "enchant", enchant)
}

fn enchant(party: &mut Party<'_>) {
    party.join(OPERATOR);
    party.step(OPERATOR, "shortens view", &[short_view()]);
    creep(party, OPERATOR, &OPERATOR_STOPS);
    party.join(MEDIC);
    party.step(MEDIC, "shortens view", &[short_view()]);
    creep(party, MEDIC, &WATCHER_STOPS);
    for line in WATCHED_COMMANDS {
        command(party, OPERATOR, &[line]);
    }
    party.step(
        OPERATOR,
        &format!("/{ANSWERED_ELSEWHERE}"),
        &[play::chat_command(ANSWERED_ELSEWHERE)],
    );
    party.leave(MEDIC);
    for line in ALONE_COMMANDS {
        command(party, OPERATOR, &[line]);
    }
    suggest(party.session(OPERATOR), ENCHANT_SUGGESTIONS);
}
