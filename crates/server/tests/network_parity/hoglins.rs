use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play;

use super::commands::{self, step_ticks_in_phase, synced_command};
use super::interaction::{OFF_HAND, Sequence};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scattered_scenarios;
use super::spawned::{last_spawned, type_id};

const SETTLE: Duration = Duration::from_millis(1500);
const DYING: Duration = Duration::from_millis(3500);
const HOGLIN: &str = "minecraft:hoglin";
const ZOGLIN: &str = "minecraft:zoglin";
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
const PLAIN: &str = r#"summon hoglin 2.5 -60 0.5 {UUID:[I;7,7,7,1],NoAI:1b,Rotation:[90f,0f],DeathLootTableSeed:11L,Tags:["plain"]}"#;
const BABY: &str = r#"summon hoglin -1.5 -60 0.5 {UUID:[I;7,7,7,2],NoAI:1b,Age:-24000,DeathLootTableSeed:12L,Tags:["baby"]}"#;
const LOVER: &str =
    r#"summon hoglin 0.5 -60 3.5 {UUID:[I;7,7,7,3],NoAI:1b,InLove:200,Tags:["lover"]}"#;
const FUNGUS: &[&str] = &["item replace entity @s weapon.mainhand with minecraft:crimson_fungus 3"];
const EMPTY: &[&str] = &["item replace entity @s weapon.mainhand with minecraft:air"];
const KINDS: &[&str] = &[
    r#"summon hoglin -3.5 -60 -3.5 {UUID:[I;7,7,7,4],NoAI:1b,IsImmuneToZombification:1b,CannotBeHunted:1b,TimeInOverworld:7,Tags:["immune"]}"#,
    r#"summon zoglin 0.5 -60 -3.5 {UUID:[I;7,7,7,5],NoAI:1b,DeathLootTableSeed:13L,Tags:["zog"]}"#,
    r#"summon zoglin 4.5 -60 -3.5 {UUID:[I;7,7,7,6],NoAI:1b,IsBaby:1b,DeathLootTableSeed:14L,Tags:["zbaby"]}"#,
];
const HURTS: &[&str] = &[
    "damage @e[tag=plain,limit=1] 2 minecraft:generic",
    "damage @e[tag=baby,limit=1] 1 minecraft:magic",
    "damage @e[tag=zog,limit=1] 1 minecraft:generic",
    "damage @e[tag=zbaby,limit=1] 1 minecraft:generic",
];
const RECORDS: &[&str] = &[
    "execute if entity @e[tag=plain,nbt={PersistenceRequired:1b}]",
    "execute unless entity @e[tag=plain,nbt={InLove:0}]",
    "execute if entity @e[tag=baby,nbt={PersistenceRequired:1b}]",
    "execute if entity @e[tag=lover,nbt={PersistenceRequired:0b}]",
    "attribute @e[tag=baby,limit=1] minecraft:attack_damage base get",
    "attribute @e[tag=plain,limit=1] minecraft:attack_damage base get",
    "data get entity @e[tag=plain,limit=1] TimeInOverworld",
    "data get entity @e[tag=plain,limit=1] IsImmuneToZombification",
    "data get entity @e[tag=immune,limit=1] IsImmuneToZombification",
    "data get entity @e[tag=immune,limit=1] TimeInOverworld",
    "data get entity @e[tag=immune,limit=1] CannotBeHunted",
    "data get entity @e[tag=zog,limit=1] IsBaby",
    "data get entity @e[tag=zbaby,limit=1] IsBaby",
    "attribute @e[tag=zbaby,limit=1] minecraft:attack_damage base get",
    "attribute @e[tag=zog,limit=1] minecraft:attack_damage base get",
];
const LOOT: &[&str] = &[
    "loot give @s kill @e[tag=plain,limit=1]",
    "loot give @s kill @e[tag=zog,limit=1]",
    "clear @s",
];
const SLAIN: &[&str] = &[
    "gamerule mob_drops true",
    "damage @e[tag=plain,limit=1] 100 minecraft:generic",
    "damage @e[tag=baby,limit=1] 100 minecraft:player_attack by @s",
    "damage @e[tag=zog,limit=1] 100 minecraft:generic",
    "damage @e[tag=zbaby,limit=1] 100 minecraft:generic",
];
const CLEAR: &[&str] = &[
    "gamerule mob_drops false",
    "kill @e[type=hoglin]",
    "kill @e[type=zoglin]",
    "kill @e[type=item]",
    "kill @e[type=experience_orb]",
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
    "gamemode creative",
    "tick freeze",
];
const BOAR: &str = r#"summon hoglin 2.1 -60 0.5 {UUID:[I;7,7,6,1],Silent:1b,PersistenceRequired:1b,Tags:["boar"],attributes:[{id:"minecraft:movement_speed",base:0.0d},{id:"minecraft:attack_damage",base:1.0d}]}"#;
const KIN: &[&str] = &[
    r#"summon hoglin 0.5 -60 2.1 {UUID:[I;7,7,6,2],Silent:1b,PersistenceRequired:1b,Tags:["kin"],attributes:[{id:"minecraft:movement_speed",base:0.0d},{id:"minecraft:attack_damage",base:1.0d}]}"#,
];
const WARM_UP: u64 = 41;
const PROVOKE: &[&str] = &[
    "gamemode survival",
    "damage @e[tag=boar,limit=1] 1 minecraft:player_attack by @s",
];
const FIGHT_TICKS: u64 = 4;
const FOUGHT: &[&str] = &[
    "data get entity @s Health",
    "data get entity @e[tag=boar,limit=1] Health",
];
const CALM: &[&str] = &[
    "gamemode creative",
    "effect give @s minecraft:instant_health 1 5 true",
];
const BOARS_GONE: &[&str] = &[
    "execute as @e[type=hoglin] run data merge entity @s {Silent:1b}",
    "kill @e[type=hoglin]",
];
const DYING_TICKS: u64 = 25;
const HALF_SHIELD: &[&str] = &[
    "item replace entity @s weapon.offhand with minecraft:shield[minecraft:blocks_attacks={damage_reductions:[{base:0f,factor:0.5f}]}]",
    "attribute @s minecraft:knockback_resistance base set 0",
];
const GORER: &str = r#"summon hoglin 2.1 -60 0.5 {UUID:[I;7,7,6,4],Silent:1b,PersistenceRequired:1b,Tags:["boar"],attributes:[{id:"minecraft:movement_speed",base:0.0d},{id:"minecraft:attack_damage",base:1.0d},{id:"minecraft:attack_knockback",base:0.0d}]}"#;
const EAST: [f32; 2] = [-90.0, 0.0];
const UNSHIELDED: &[&str] = &[
    "item replace entity @s weapon.offhand with minecraft:air",
    "attribute @s minecraft:knockback_resistance base set 1",
];
const TUSKER: &str = r#"summon zoglin 2.1 -60 0.5 {UUID:[I;7,7,6,3],Silent:1b,PersistenceRequired:1b,Tags:["tusker"],attributes:[{id:"minecraft:movement_speed",base:0.0d},{id:"minecraft:attack_damage",base:1.0d}]}"#;
const PROVOKE_ZOGLIN: &[&str] = &[
    "gamemode survival",
    "damage @e[tag=tusker,limit=1] 1 minecraft:player_attack by @s",
];
const ZOGLIN_GONE: &[&str] = &[
    "gamemode creative",
    "kill @e[type=zoglin]",
    "attribute @s minecraft:knockback_resistance base reset",
    UNTEAM,
];

const PENS: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule mob_drops false",
    "difficulty normal",
    "tp @s 0.5 -60 0.5 -90 0",
    "tick freeze",
    "fill 18 -61 -2 22 -57 2 minecraft:glass hollow",
    "fill 18 -61 4 22 -57 8 minecraft:glass hollow",
    "fill 18 -61 10 22 -57 14 minecraft:glass hollow",
    "fill 18 -61 16 22 -57 20 minecraft:glass hollow",
];
const TURNING: &str = r#"summon hoglin 20.5 -60 0.5 {Silent:1b,PersistenceRequired:1b,CustomName:"Tusk",attributes:[{id:"minecraft:movement_speed",base:0.0d}]}"#;
const PENNED: &[&str] = &[
    r#"summon hoglin 20.5 -60 6.5 {Silent:1b,Age:-24000,attributes:[{id:"minecraft:movement_speed",base:0.0d}]}"#,
    r#"summon hoglin 20.5 -60 12.5 {Silent:1b,IsImmuneToZombification:1b,attributes:[{id:"minecraft:movement_speed",base:0.0d}]}"#,
    r#"summon hoglin 20.5 -60 18.5 {Silent:1b,NoAI:1b}"#,
];
const ALMOST: u64 = 299;
const HALFWAY: &[&str] = &[
    "execute if entity @e[type=hoglin,x=20,y=-60,z=0,distance=..2,nbt={TimeInOverworld:299}]",
    "execute if entity @e[type=hoglin,x=20,y=-60,z=12,distance=..2,nbt={TimeInOverworld:0}]",
    "execute if entity @e[type=hoglin,x=20,y=-60,z=18,distance=..2,nbt={TimeInOverworld:0}]",
];
const FINISH: u64 = 4;
const CONVERTED: &[&str] = &[
    "execute unless entity @e[type=hoglin,x=20,y=-60,z=0,distance=..2]",
    r#"execute if entity @e[type=zoglin,x=20,y=-60,z=0,distance=..2,nbt={IsBaby:0b,Silent:1b,PersistenceRequired:1b,CustomName:"Tusk",active_effects:[{id:"minecraft:nausea",amplifier:0b}]}]"#,
    "execute if entity @e[type=zoglin,x=20,y=-60,z=6,distance=..2,nbt={IsBaby:1b}]",
    r#"execute if entity @e[type=zoglin,x=20,y=-60,z=6,distance=..2,nbt={attributes:[{id:"minecraft:attack_damage",base:0.5d}]}]"#,
    "execute if entity @e[type=hoglin,x=20,y=-60,z=12,distance=..2]",
    "execute if entity @e[type=hoglin,x=20,y=-60,z=18,distance=..2]",
];
const PENS_GONE: &[&str] = &["kill @e[type=zoglin]", "kill @e[type=hoglin]"];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scattered_scenarios(
        (vanilla, None),
        (ours, None),
        "hoglins",
        &[(OPERATOR, herd), (OPERATOR, fight), (OPERATOR, conversion)],
    )
}

fn summon(session: &mut Session, commands: &[&str]) -> i32 {
    commands::run(session, commands);
    last_spawned(session, HOGLIN)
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
    let plain = summon(session, &[PLAIN]);
    let baby = summon(session, &[BABY]);
    let lover = summon(session, &[LOVER]);
    commands::run(session, FUNGUS);
    session.step("feeds a hoglin", &[use_on(plain)], SETTLE);
    session.step("feeds a baby hoglin", &[use_on(baby)], SETTLE);
    session.step("feeds a hoglin in love", &[use_on(lover)], SETTLE);
    commands::run(session, EMPTY);
    commands::run(session, KINDS);
    commands::run(session, HURTS);
    commands::run(session, RECORDS);
    commands::run(session, LOOT);
    commands::run(session, AWAY);
    commands::run(session, SLAIN);
    session.step("waits for the slain to drop", &[], DYING);
    commands::run(session, CLEAR);
    session.step("waits for the herd to die", &[], DYING);
    commands::run(session, BACK);
}

fn fight(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    session.transcript.mask_mob_heads = true;
    session
        .transcript
        .hidden_mover_kinds
        .extend([type_id(HOGLIN), type_id(ZOGLIN)]);
    commands::run(session, CELL);
    let summoned = synced_command(session, BOAR, SETTLE);
    commands::run(session, KIN);
    step_ticks_in_phase(session, summoned, WARM_UP);
    commands::run(session, PROVOKE);
    step_ticks_in_phase(session, summoned, FIGHT_TICKS);
    commands::run(session, FOUGHT);
    commands::run(session, CALM);
    super::combat::forgotten(session);
    session.transcript.hide_system_chat = true;
    commands::run(session, BOARS_GONE);
    step_ticks_in_phase(session, summoned, DYING_TICKS);
    session.transcript.hide_system_chat = false;
    commands::run(session, HALF_SHIELD);
    commands::run(session, &[GORER]);
    step_ticks_in_phase(session, summoned, WARM_UP);
    session.step(
        "raises a shield that blocks half toward the hoglin",
        &[Sequence::starting_at(1).use_item(OFF_HAND, EAST)],
        SETTLE,
    );
    commands::run(session, PROVOKE);
    step_ticks_in_phase(session, summoned, FIGHT_TICKS);
    commands::run(session, FOUGHT);
    commands::run(session, CALM);
    super::combat::forgotten(session);
    commands::run(session, UNSHIELDED);
    session.transcript.hide_system_chat = true;
    commands::run(session, BOARS_GONE);
    step_ticks_in_phase(session, summoned, DYING_TICKS);
    session.transcript.hide_system_chat = false;
    commands::run(session, &[TUSKER]);
    step_ticks_in_phase(session, summoned, WARM_UP);
    commands::run(session, PROVOKE_ZOGLIN);
    step_ticks_in_phase(session, summoned, FIGHT_TICKS);
    commands::run(session, FOUGHT);
    session.transcript.hide_system_chat = true;
    commands::run(session, ZOGLIN_GONE);
    super::combat::forgotten(session);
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
