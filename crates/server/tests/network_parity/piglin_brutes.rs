use std::net::SocketAddr;
use std::time::Duration;

use calcite_data::entity_data_ids::MOB_DATA_MOB_FLAGS_ID;
use calcite_protocol::play;

use super::commands::{self, step_ticks_at_once, step_ticks_in_phase, synced_command};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scattered_scenarios;
use super::spawned::last_spawned;

const SETTLE: Duration = Duration::from_millis(1500);
const DYING: Duration = Duration::from_millis(3500);
const BRUTE: &str = "minecraft:piglin_brute";
const HOME: &str = "tp @s 0.5 -60 0.5 0 0";

const SETUP: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule mob_drops false",
    "team add calm",
    "team modify calm collisionRule never",
    "team join calm @s",
    HOME,
];
const UNTEAM: &str = "team remove calm";
const AWAY: &[&str] = &["tp @s 0.5 -60 -20 0 0"];
const BACK: &[&str] = &[HOME, UNTEAM];
const PLAIN: &str = r#"summon piglin_brute 2.5 -60 0.5 {UUID:[I;7,7,10,1],NoAI:1b,Rotation:[90f,0f],DeathLootTableSeed:21L,Tags:["plain"]}"#;
const KINDS: &[&str] = &[
    r#"summon piglin_brute -3.5 -60 -3.5 {UUID:[I;7,7,10,2],NoAI:1b,Silent:1b,IsImmuneToZombification:1b,TimeInOverworld:7,CanPickUpLoot:0b,Tags:["immune"]}"#,
];
const HURTS: &[&str] = &[
    "damage @e[tag=plain,limit=1] 2 minecraft:generic",
    "execute as @e[type=piglin_brute] run data merge entity @s {Silent:1b}",
];
const GOLD: &[&str] = &["item replace entity @s weapon.mainhand with minecraft:gold_ingot"];
const EMPTY: &[&str] = &["item replace entity @s weapon.mainhand with minecraft:air"];
const RECORDS: &[&str] = &[
    "data get entity @e[tag=plain,limit=1] equipment",
    "execute if entity @e[tag=plain,nbt={CanPickUpLoot:1b,PersistenceRequired:0b}]",
    "data get entity @e[tag=plain,limit=1] TimeInOverworld",
    "data get entity @e[tag=plain,limit=1] IsImmuneToZombification",
    "data get entity @e[tag=plain,limit=1] Health",
    "attribute @e[tag=plain,limit=1] minecraft:max_health get",
    "attribute @e[tag=plain,limit=1] minecraft:attack_damage get",
    "attribute @e[tag=plain,limit=1] minecraft:movement_speed get",
    "attribute @e[tag=plain,limit=1] minecraft:follow_range base get",
    "data get entity @e[tag=immune,limit=1] IsImmuneToZombification",
    "data get entity @e[tag=immune,limit=1] TimeInOverworld",
    "data get entity @e[tag=immune,limit=1] CanPickUpLoot",
];
const LOOT: &[&str] = &["loot give @s kill @e[tag=plain,limit=1]", "clear @s"];
const SLAIN: &[&str] = &[
    "gamerule mob_drops true",
    "damage @e[tag=plain,limit=1] 100 minecraft:generic",
];
const CLEAR: &[&str] = &[
    "gamerule mob_drops false",
    "kill @e[type=piglin_brute]",
    "kill @e[type=item]",
    "kill @e[type=experience_orb]",
];

const SPAWNED: &str = "summon piglin_brute 3.5 -60 3.5";
const FINALIZED: &[&str] = &[
    "data get entity @e[type=piglin_brute,limit=1] equipment",
    "data get entity @e[type=piglin_brute,limit=1] Brain.memories",
];
const SPAWNED_GONE: &[&str] = &[
    "execute as @e[type=piglin_brute] run data merge entity @s {Silent:1b}",
    "kill @e[type=piglin_brute]",
];

const CELL: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule mob_drops false",
    "difficulty normal",
    "gamerule advance_time false",
    "time set noon",
    "team add calm",
    "team modify calm collisionRule never",
    "team join calm @s",
    "tp @s 0.5 -60 0.5 -90 0",
    "attribute @s minecraft:knockback_resistance base set 1",
    "item replace entity @s armor.head with minecraft:golden_helmet",
    "gamemode creative",
    "tick freeze",
];
const GUARD: &str = r#"summon piglin_brute 1.4 -60 0.5 {UUID:[I;7,7,10,3],Silent:1b,PersistenceRequired:1b,Tags:["guard"],attributes:[{id:"minecraft:movement_speed",base:0.0d},{id:"minecraft:attack_damage",base:1.0d}]}"#;
const KIN: &[&str] = &[
    r#"summon piglin 0.5 -60 1.8 {UUID:[I;7,7,10,4],Silent:1b,PersistenceRequired:1b,Tags:["kin"],attributes:[{id:"minecraft:movement_speed",base:0.0d},{id:"minecraft:attack_damage",base:1.0d}]}"#,
];
const WARM_UP: u64 = 41;
const PROVOKE: &[&str] = &[
    "gamemode survival",
    "damage @e[tag=guard,limit=1] 1 minecraft:player_attack by @s",
];
const FIGHT_TICKS: u64 = 4;
const FOUGHT: &[&str] = &[
    "data get entity @s Health",
    "data get entity @e[tag=guard,limit=1] Health",
    "data get entity @e[tag=guard,limit=1] Brain.memories.\"minecraft:angry_at\"",
    "data get entity @e[tag=kin,limit=1] Brain.memories.\"minecraft:angry_at\"",
];
const CALM: &[&str] = &[
    "gamemode creative",
    "effect give @s minecraft:instant_health 1 5 true",
];
const FIGHT_GONE: &[&str] = &[
    "kill @e[type=piglin_brute]",
    "kill @e[type=piglin]",
    "item replace entity @s armor.head with minecraft:air",
    "attribute @s minecraft:knockback_resistance base reset",
    UNTEAM,
];
const DYING_TICKS: u64 = 25;

const PENS: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule mob_drops false",
    "difficulty normal",
    "tp @s 0.5 -60 0.5 -90 0",
    "tick freeze",
    "fill 18 -61 -2 22 -57 2 minecraft:glass hollow",
    "fill 18 -61 4 22 -57 8 minecraft:glass hollow",
];
const TURNING: &str = r#"summon piglin_brute 20.5 -60 0.5 {Silent:1b,PersistenceRequired:1b,CustomName:"Tusker",equipment:{mainhand:{id:"minecraft:golden_axe",count:1}},attributes:[{id:"minecraft:movement_speed",base:0.0d}]}"#;
const PENNED: &[&str] = &[
    r#"summon piglin_brute 20.5 -60 6.5 {Silent:1b,IsImmuneToZombification:1b,attributes:[{id:"minecraft:movement_speed",base:0.0d}]}"#,
];
const ALMOST: u64 = 299;
const HALFWAY: &[&str] = &[
    "execute if entity @e[type=piglin_brute,x=20,y=-60,z=0,distance=..2,nbt={TimeInOverworld:299}]",
    "execute if entity @e[type=piglin_brute,x=20,y=-60,z=6,distance=..2,nbt={TimeInOverworld:0}]",
];
const FINISH: u64 = 4;
const CONVERTED: &[&str] = &[
    "execute unless entity @e[type=piglin_brute,x=20,y=-60,z=0,distance=..2]",
    r#"execute if entity @e[type=zombified_piglin,x=20,y=-60,z=0,distance=..2,nbt={Silent:1b,PersistenceRequired:1b,CanPickUpLoot:1b,CustomName:"Tusker",active_effects:[{id:"minecraft:nausea",amplifier:0b,duration:200}]}]"#,
    "data get entity @e[type=zombified_piglin,x=20,y=-60,z=0,distance=..2,limit=1] equipment",
    "execute if entity @e[type=piglin_brute,x=20,y=-60,z=6,distance=..2]",
];
const PENS_GONE: &[&str] = &[
    "data remove entity @e[type=zombified_piglin,limit=1] CustomName",
    "kill @e[type=zombified_piglin]",
    "kill @e[type=piglin_brute]",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scattered_scenarios(
        (vanilla, None),
        (ours, None),
        "piglin-brutes",
        &[
            (OPERATOR, herd),
            (OPERATOR, spawned),
            (OPERATOR, fight),
            (OPERATOR, conversion),
        ],
    )
}

fn use_on(target: i32) -> Vec<u8> {
    play::interact(&play::InteractRequest {
        entity: target,
        hand: 0,
        location: [0.0, 0.5, 0.0],
        secondary: false,
    })
}

fn herd(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    session.transcript.scattered_drops = true;
    commands::run(session, SETUP);
    commands::run(session, &[PLAIN]);
    let plain = last_spawned(session, BRUTE);
    commands::run(session, HURTS);
    commands::run(session, GOLD);
    session.step("offers gold to a brute", &[use_on(plain)], SETTLE);
    commands::run(session, EMPTY);
    commands::run(session, KINDS);
    commands::run(session, RECORDS);
    commands::run(session, LOOT);
    commands::run(session, AWAY);
    commands::run(session, SLAIN);
    session.step("waits for the slain to drop", &[], DYING);
    commands::run(session, CLEAR);
    session.step("waits for the herd to die", &[], DYING);
    commands::run(session, BACK);
}

fn spawned(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    session.transcript.dropped_data = vec![MOB_DATA_MOB_FLAGS_ID];
    commands::run(
        session,
        &[
            "gamerule random_tick_speed 0",
            "gamerule mob_drops false",
            "tick freeze",
            HOME,
        ],
    );
    commands::run(session, &[SPAWNED]);
    commands::run(session, FINALIZED);
    session.transcript.hide_system_chat = true;
    commands::run(session, SPAWNED_GONE);
    step_ticks_at_once(session, DYING_TICKS);
}

fn fight(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    session.transcript.mask_mob_heads = true;
    commands::run(session, CELL);
    let summoned = synced_command(session, GUARD, SETTLE);
    commands::run(session, KIN);
    step_ticks_in_phase(session, summoned, WARM_UP);
    commands::run(session, PROVOKE);
    step_ticks_in_phase(session, summoned, FIGHT_TICKS);
    commands::run(session, FOUGHT);
    commands::run(session, CALM);
    session.transcript.hide_system_chat = true;
    commands::run(session, FIGHT_GONE);
    step_ticks_in_phase(session, summoned, DYING_TICKS);
}

fn conversion(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    commands::run(session, PENS);
    let summoned = synced_command(session, TURNING, SETTLE);
    commands::run(session, PENNED);
    step_ticks_in_phase(session, summoned, ALMOST);
    commands::run(session, HALFWAY);
    step_ticks_in_phase(session, summoned, FINISH);
    commands::run(session, CONVERTED);
    session.transcript.hide_system_chat = true;
    commands::run(session, PENS_GONE);
    step_ticks_in_phase(session, summoned, DYING_TICKS);
}
