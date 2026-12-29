use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play::{self, ItemAction, MovePlayer, PlayerAction};

use super::combat::forgotten;
use super::commands::{self, step_ticks_in_phase, synced_command};
use super::interaction::{MAIN_HAND, Sequence, single};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;
use super::spawned::type_id;

const ANY_ENTITY: i32 = 0;
const GROUND: f64 = -60.0;
const LOOK: [f32; 2] = [-90.0, 10.0];
const CHARGER: &str = "item replace entity @s weapon.mainhand with iron_spear[unbreakable={},kinetic_weapon={contact_cooldown_ticks:1000,delay_ticks:2,dismount_conditions:{max_duration_ticks:1000,min_speed:11.0f},knockback_conditions:{max_duration_ticks:1000,min_speed:5.1f},damage_conditions:{max_duration_ticks:1000,min_relative_speed:4.6f},damage_multiplier:0.95f,sound:\"minecraft:item.spear.use\"}]";
const RIDDEN_PIG: &str = r#"{NoAI:1b,Silent:1b,DeathLootTable:"minecraft:empty",attributes:[{id:"minecraft:max_health",base:100.0d}],Health:100.0f,Passengers:[{id:"minecraft:chicken",NoAI:1b,Silent:1b,DeathLootTable:"minecraft:empty",attributes:[{id:"minecraft:max_health",base:100.0d}],Health:100.0f}]}"#;
const SETTLE: Duration = Duration::from_millis(1500);
const FORGET: Duration = Duration::from_millis(5500);
const PIG: &str = r#"{NoAI:1b,Silent:1b,DeathLootTable:"minecraft:empty",attributes:[{id:"minecraft:max_health",base:100.0d}],Health:100.0f}"#;
const SCENE: &[&str] = &[
    "gamerule natural_health_regeneration false",
    "tp @s 0.5 -60 0.5 -90 20",
    "fill -4 -61 -4 12 -61 4 stone",
    "item replace entity @s weapon.mainhand with iron_spear",
];

const LIST: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule mob_drops false",
    "gamerule natural_health_regeneration false",
    "difficulty normal",
    "gamerule advance_time false",
    "time set midnight",
    "fill -4 -61 -4 12 -61 4 stone",
    "tp @s 0.9 -60 0.5 -90 0",
    "tick freeze",
];
const WARM_UP_TICKS: u64 = 2;
const RAISE_TICKS: u64 = 43;
const LUNGE: f64 = 1.4;
const STRUCK_TICKS: u64 = 5;
const DYING_TICKS: u64 = 25;
const THAW: &[&str] = &["tick unfreeze"];

struct Lancer {
    kind: &'static str,
    summon: &'static str,
    engage: &'static [&'static str],
    lanced: &'static [&'static str],
    gone: &'static [&'static str],
}

const ZOMBIE: Lancer = Lancer {
    kind: "minecraft:zombie",
    summon: r#"summon zombie 3.5 -60 0.5 {UUID:[I;7,7,20,1],NoAI:1b,OnGround:1b,Silent:1b,PersistenceRequired:1b,Rotation:[90f,0f],Tags:["lancer"],attributes:[{id:"minecraft:movement_speed",base:0.0d},{id:"minecraft:knockback_resistance",base:1.0d}],equipment:{mainhand:{id:"minecraft:golden_spear",count:1}}}"#,
    engage: &[
        "tp @s 0.5 -60 0.5 -90 0",
        "gamemode survival",
        "data merge entity @e[tag=lancer,limit=1] {NoAI:0b}",
        "damage @e[tag=lancer,limit=1] 1 minecraft:player_attack by @s",
    ],
    lanced: &[
        "data get entity @s Health",
        "data get entity @e[tag=lancer,limit=1] equipment",
    ],
    gone: &[
        "gamemode creative",
        "effect give @s minecraft:instant_health 1 5 true",
        "kill @e[tag=lancer]",
    ],
};
const ZOMBIFIED_PIGLIN: Lancer = Lancer {
    kind: "minecraft:zombified_piglin",
    summon: r#"summon zombified_piglin 3.5 -60 0.5 {UUID:[I;7,7,20,3],NoAI:1b,OnGround:1b,Silent:1b,PersistenceRequired:1b,Rotation:[90f,0f],Tags:["zombified_lancer"],attributes:[{id:"minecraft:movement_speed",base:0.0d,modifiers:[{id:"minecraft:pinned",amount:-1.0d,operation:"add_multiplied_total"}]},{id:"minecraft:knockback_resistance",base:1.0d}],equipment:{mainhand:{id:"minecraft:golden_spear",count:1}}}"#,
    engage: &[
        "tp @s 0.5 -60 0.5 -90 0",
        "gamemode survival",
        "data merge entity @e[tag=zombified_lancer,limit=1] {NoAI:0b}",
        "damage @e[tag=zombified_lancer,limit=1] 1 minecraft:player_attack by @s",
    ],
    lanced: &[
        "data get entity @s Health",
        "data get entity @e[tag=zombified_lancer,limit=1] equipment",
    ],
    gone: &[
        "gamemode creative",
        "effect give @s minecraft:instant_health 1 5 true",
        "kill @e[tag=zombified_lancer]",
    ],
};
const PIGLIN: Lancer = Lancer {
    kind: "minecraft:piglin",
    summon: r#"summon piglin 3.5 -60 0.5 {UUID:[I;7,7,20,2],NoAI:1b,Silent:1b,PersistenceRequired:1b,IsImmuneToZombification:1b,Rotation:[90f,0f],Tags:["piglin_lancer"],attributes:[{id:"minecraft:movement_speed",base:0.0d},{id:"minecraft:knockback_resistance",base:1.0d}],equipment:{mainhand:{id:"minecraft:golden_spear",count:1}}}"#,
    engage: &[
        "tp @s 0.5 -60 0.5 -90 0",
        "gamemode survival",
        "data merge entity @e[tag=piglin_lancer,limit=1] {NoAI:0b}",
        "damage @e[tag=piglin_lancer,limit=1] 1 minecraft:player_attack by @s",
    ],
    lanced: &[
        "data get entity @s Health",
        "data get entity @e[tag=piglin_lancer,limit=1] equipment",
        "data get entity @e[tag=piglin_lancer,limit=1] Brain",
    ],
    gone: &[
        "gamemode creative",
        "effect give @s minecraft:instant_health 1 5 true",
        "kill @e[tag=piglin_lancer]",
    ],
};

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "spears",
        &[
            (OPERATOR, stab),
            (OPERATOR, zombie_lancer),
            (OPERATOR, zombified_lancer),
            (OPERATOR, piglin_lancer),
        ],
    )
}

fn lunge_to(x: f64) -> Vec<u8> {
    play::move_player(&MovePlayer {
        position: Some([x, GROUND, 0.5]),
        rotation: None,
        on_ground: true,
        horizontal_collision: false,
    })
}

fn zombie_lancer(session: &mut Session) {
    lance(session, &ZOMBIE);
}

fn zombified_lancer(session: &mut Session) {
    lance(session, &ZOMBIFIED_PIGLIN);
}

fn piglin_lancer(session: &mut Session) {
    lance(session, &PIGLIN);
}

fn lance(session: &mut Session, lancer: &Lancer) {
    session.transcript.confirm_teleports = true;
    session.transcript.mask_mob_heads = true;
    session
        .transcript
        .hidden_mover_kinds
        .push(type_id(lancer.kind));
    commands::run(session, LIST);
    let summoned = synced_command(session, lancer.summon, SETTLE);
    step_ticks_in_phase(session, summoned, WARM_UP_TICKS);
    commands::run(session, lancer.engage);
    step_ticks_in_phase(session, summoned, RAISE_TICKS);
    session.step("rushes onto the raised spear", &[lunge_to(LUNGE)], SETTLE);
    step_ticks_in_phase(session, summoned, 1);
    session.step("stops", &[play::client_tick_end()], SETTLE);
    forgotten(session);
    step_ticks_in_phase(session, summoned, STRUCK_TICKS);
    commands::run(session, lancer.lanced);
    session.transcript.hide_system_chat = true;
    commands::run(session, lancer.gone);
    step_ticks_in_phase(session, summoned, DYING_TICKS);
    commands::run(session, THAW);
}

fn run(session: &mut Session, command: &str) {
    session.step(
        &format!("/{command}"),
        &[play::chat_command(command)],
        SETTLE,
    );
}

fn stab(session: &mut Session) {
    for command in SCENE {
        run(session, command);
    }
    run(session, &format!("summon pig 3.5 -60 0.5 {PIG}"));
    run(session, &format!("summon pig 4.5 -60 0.5 {PIG}"));
    session.step(
        "stabs through both pigs",
        &[single(ItemAction::Stab)],
        SETTLE,
    );
    session.step(
        "stabs twice at once, the second time before the spear recharges",
        &[single(ItemAction::Stab), single(ItemAction::Stab)],
        SETTLE,
    );
    session.step(
        "starts sprinting",
        &[play::player_command(
            ANY_ENTITY,
            PlayerAction::StartSprinting,
        )],
        SETTLE,
    );
    session.step(
        "stabs both pigs while sprinting",
        &[single(ItemAction::Stab)],
        SETTLE,
    );
    session.step(
        "waits until the pigs forget who hit them",
        &[play::client_tick_end()],
        FORGET,
    );
    run(session, "kill @e[type=pig]");
    run(
        session,
        "summon wind_charge 3.0 -59.5 0.5 {Motion:[0.0d,0.0d,0.0d],acceleration_power:0.0d}",
    );
    session.step(
        "stabs the wind charge back",
        &[single(ItemAction::Stab)],
        SETTLE,
    );
    run(session, "kill @e[type=wind_charge]");
    charge(session);
}

fn step_to(x: f64) -> [Vec<u8>; 2] {
    let movement = MovePlayer {
        position: Some([x, GROUND, 0.5]),
        rotation: None,
        on_ground: true,
        horizontal_collision: false,
    };
    [play::move_player(&movement), play::client_tick_end()]
}

fn charge(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    let hand = Sequence::default();
    run(session, "tp @s 0.0 -60 0.5 -90 10");
    run(session, CHARGER);
    run(session, &format!("summon pig 5.5 -60 0.5 {PIG}"));
    run(session, &format!("summon pig 6.5 -60 0.5 {RIDDEN_PIG}"));
    session.step(
        "raises the spear",
        &[hand.use_item(MAIN_HAND, LOOK)],
        SETTLE,
    );
    session.step("stands still with it", &[play::client_tick_end()], SETTLE);
    session.step("charges into the pigs", &step_to(0.5), SETTLE);
    session.step("stops", &[play::client_tick_end()], SETTLE);
    session.step(
        "lowers the spear",
        &[single(ItemAction::ReleaseUseItem)],
        SETTLE,
    );
    session.step(
        "waits until the pig forgets the charge",
        &[play::client_tick_end()],
        FORGET,
    );
    run(session, "kill @e[type=!player]");
    run(session, "tp @s 0.0 -60 0.5 -90 10");
    session.step("raises it again", &[hand.use_item(MAIN_HAND, LOOK)], SETTLE);
    run(session, &format!("summon pig 5.5 -60 0.5 {RIDDEN_PIG}"));
    session.step("rushes the ridden pig", &step_to(0.6), SETTLE);
    session.step("stops again", &[play::client_tick_end()], SETTLE);
    session.step(
        "lowers the spear again",
        &[single(ItemAction::ReleaseUseItem)],
        SETTLE,
    );
    run(session, "data get entity @s SelectedItem");
    session.step(
        "waits until the ridden pig forgets the rush",
        &[play::client_tick_end()],
        FORGET,
    );
    run(session, "kill @e[type=!player]");
}
