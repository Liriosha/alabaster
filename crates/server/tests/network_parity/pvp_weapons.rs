use std::net::SocketAddr;

use calcite_protocol::play::{self, ItemAction, MovePlayer};

use super::combat::{
    HURT_COOLDOWN_TICKS, OPERATOR_STOPS, VICTIM, WATCHER_STOPS, command, creep, sprint,
};
use super::interaction::{MAIN_HAND, OFF_HAND, Sequence, single};
use super::party::{Party, compare_parties};
use super::players::OPERATOR;
use super::pvp::{equip, victim_id};
use super::sight::{punch, short_view};

const HURT_MEMORY_TICKS: u32 = 120;
const WEST: [f32; 2] = [90.0, 0.0];
const EAST: [f32; 2] = [-90.0, 0.0];
const SETUP: &[&str] = &[
    "tp @s 5.5 -60 0.5 -90 0",
    "fill 0 -61 -3 12 -61 3 stone",
    "item replace entity Victim weapon.offhand with shield",
];
const AXE: &str = "item replace entity @s weapon.mainhand with iron_axe";
const SPEAR: &str = "item replace entity @s weapon.mainhand with iron_spear";
const LUNGE: &str =
    r#"item replace entity @s weapon.mainhand with iron_spear[enchantments={"minecraft:lunge":2}]"#;
const RIPTIDE: &[&str] = &[
    "fill 3 -60 -2 9 -60 2 water",
    r#"item replace entity @s weapon.mainhand with trident[enchantments={"minecraft:riptide":1}]"#,
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), "pvp-weapons", fight)
}

fn run(party: &mut Party<'_>, lines: &[&str]) {
    for line in lines {
        command(party, OPERATOR, &[line]);
    }
}

fn hit(party: &mut Party<'_>, label: &str) {
    let victim = victim_id(party);
    party.step(OPERATOR, label, &[play::attack(victim), punch()]);
    sprint(party, HURT_COOLDOWN_TICKS);
}

fn stab(party: &mut Party<'_>, label: &str) {
    party.step(OPERATOR, label, &[single(ItemAction::Stab)]);
    sprint(party, HURT_COOLDOWN_TICKS);
}

fn shield(party: &mut Party<'_>, victim_hand: &Sequence) {
    party.step(
        VICTIM,
        "raises the shield toward the operator",
        &[victim_hand.use_item(OFF_HAND, WEST)],
    );
    hit(party, "punches the raised shield");
    equip(party, AXE);
    hit(party, "disables the shield with an axe");
    hit(party, "hits the victim once the shield is down");
}

fn wade(party: &mut Party<'_>) {
    let movement = MovePlayer {
        position: Some([4.5, -60.0, 0.5]),
        rotation: None,
        on_ground: true,
        horizontal_collision: false,
    };
    party.step(
        OPERATOR,
        "wades into the water",
        &[play::move_player(&movement), play::client_tick_end()],
    );
}

fn fight(party: &mut Party<'_>) {
    party.join(OPERATOR);
    party.step(OPERATOR, "shortens view", &[short_view()]);
    command(
        party,
        OPERATOR,
        &["gamerule natural_health_regeneration false"],
    );
    creep(party, OPERATOR, &OPERATOR_STOPS);
    party.join(VICTIM);
    party.step(VICTIM, "shortens view", &[short_view()]);
    creep(party, VICTIM, &WATCHER_STOPS);
    party.confirm_teleports(OPERATOR);
    run(party, SETUP);
    let victim_hand = Sequence::default();
    shield(party, &victim_hand);
    equip(party, SPEAR);
    stab(party, "stabs the victim with a spear");
    equip(party, LUNGE);
    stab(party, "lunges into the victim");
    run(party, &["effect give Victim instant_health 1 3"]);
    run(party, &RIPTIDE[..1]);
    wade(party);
    equip(party, RIPTIDE[1]);
    let hand = Sequence::default();
    party.step(
        OPERATOR,
        "raises the riptide trident",
        &[hand.use_item(MAIN_HAND, EAST)],
    );
    party.step(
        OPERATOR,
        "spins into the victim",
        &[single(ItemAction::ReleaseUseItem)],
    );
    run(party, &["fill 3 -60 -2 9 -60 2 air"]);
    sprint(party, HURT_MEMORY_TICKS);
    party.leave(VICTIM);
}
