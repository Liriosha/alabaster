use std::net::SocketAddr;

use calcite_protocol::play::{self, MovePlayer, PlayerAction};

use super::combat::{
    HURT_COOLDOWN_TICKS, OPERATOR_STOPS, VICTIM, WATCHER_STOPS, command, creep, sprint,
};
use super::farm::entity_kind;
use super::party::{Party, compare_parties};
use super::players::{OPERATOR, uuid_array};
use super::sight::{punch, short_view};

const ANY_ENTITY: i32 = 0;
const HURT_MEMORY_TICKS: u32 = 120;
const GROUND: f64 = -60.0;
const STANCE: [f64; 3] = [5.5, GROUND, 0.5];
const PIG: &str = r#"{NoAI:1b,Silent:1b,DeathLootTable:"minecraft:empty",attributes:[{id:"minecraft:max_health",base:100.0d}],Health:100.0f}"#;
const SETUP: &[&str] = &[
    "gamerule keep_inventory true",
    "gamerule mob_drops false",
    "tp @s 5.5 -60 0.5 -90 0",
    "fill 3 -61 -3 12 -61 3 stone",
];
const SWORD: &str = "item replace entity @s weapon.mainhand with iron_sword";
const KNOCKBACK_STICK: &str =
    r#"item replace entity @s weapon.mainhand with stick[enchantments={"minecraft:knockback":2}]"#;
const BARE: &str = "item replace entity @s weapon.mainhand with air";
const TEAM: &[&str] = &[
    "team add duelists",
    "team join duelists Operator Victim",
    "team modify duelists friendlyFire false",
];
const FRIENDLY: &[&str] = &["team modify duelists friendlyFire true"];
const PEACE: &[&str] = &["team remove duelists", "gamerule pvp false"];
const WAR: &[&str] = &["gamerule pvp true"];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), "pvp", duel)
}

fn run(party: &mut Party<'_>, lines: &[&str]) {
    for line in lines {
        command(party, OPERATOR, &[line]);
    }
}

pub fn equip(party: &mut Party<'_>, line: &str) {
    command(party, OPERATOR, &[line]);
    sprint(party, HURT_COOLDOWN_TICKS);
}

pub fn victim_id(party: &mut Party<'_>) -> i32 {
    let player = entity_kind("minecraft:player");
    let spawned = &party.session(OPERATOR).transcript.spawned;
    spawned
        .iter()
        .rev()
        .find(|(_, kind)| *kind == player)
        .map(|(id, _)| *id)
        .expect("the operator sees the victim")
}

fn hit(party: &mut Party<'_>, label: &str) {
    let victim = victim_id(party);
    party.step(OPERATOR, label, &[play::attack(victim), punch()]);
    sprint(party, HURT_COOLDOWN_TICKS);
}

fn moved(position: [f64; 3], on_ground: bool) -> Vec<u8> {
    play::move_player(&MovePlayer {
        position: Some(position),
        rotation: None,
        on_ground,
        horizontal_collision: false,
    })
}

fn leap_and_hit(party: &mut Party<'_>) {
    let [x, y, z] = STANCE;
    let victim = victim_id(party);
    let leap = [
        moved([x, y + 1.0, z], false),
        play::client_tick_end(),
        moved([x, y + 0.75, z], false),
        play::client_tick_end(),
        play::attack(victim),
        punch(),
        moved(STANCE, true),
        play::client_tick_end(),
    ];
    party.step(OPERATOR, "leaps and hits the victim while falling", &leap);
    sprint(party, HURT_COOLDOWN_TICKS);
}

fn sprint_and_hit(party: &mut Party<'_>) {
    party.step(
        OPERATOR,
        "starts sprinting",
        &[play::player_command(
            ANY_ENTITY,
            PlayerAction::StartSprinting,
        )],
    );
    hit(party, "hits the victim while sprinting");
}

fn duel(party: &mut Party<'_>) {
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
    hit(party, "punches the victim");
    leap_and_hit(party);
    sprint_and_hit(party);
    equip(party, KNOCKBACK_STICK);
    hit(party, "knocks the victim back");
    command(party, OPERATOR, &[&format!("summon pig 7.5 -60 1.5 {PIG}")]);
    command(
        party,
        OPERATOR,
        &[&format!(
            "summon wolf 7.5 -60 -0.5 {{NoAI:1b,Silent:1b,UUID:[I;7,7,7,1],Owner:{}}}",
            uuid_array(OPERATOR)
        )],
    );
    equip(party, SWORD);
    hit(party, "sweeps the victim and the pig but not its own wolf");
    equip(party, BARE);
    run(party, TEAM);
    hit(party, "can't hurt a team mate");
    run(party, FRIENDLY);
    hit(party, "hurts a team mate with friendly fire");
    run(party, PEACE);
    hit(party, "can't hurt anyone without pvp");
    run(party, WAR);
    command(party, OPERATOR, &["damage Victim 4"]);
    sprint(party, HURT_COOLDOWN_TICKS);
    equip(party, SWORD);
    hit(party, "kills the victim");
    command(party, OPERATOR, &["kill @e[type=pig]"]);
    command(party, OPERATOR, &["kill @e[type=wolf]"]);
    sprint(party, HURT_MEMORY_TICKS);
    party.leave(VICTIM);
}
