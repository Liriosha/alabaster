use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play;

use super::commands;
use super::join::Session;
use super::players::{OPERATOR, uuid_array};
use super::scenario::compare_scattered_scenarios;

pub const GROUP: &str = "angry-loads";

const SETTLE: Duration = Duration::from_millis(1500);
const UNLOADING: Duration = Duration::from_millis(4000);
const DYING: Duration = Duration::from_millis(3000);
const PERFORM_RESPAWN: i32 = 0;
const HOME: &str = "tp @s 0.5 -60 -6.5 0 0";

const SETUP: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule mob_drops false",
    "difficulty normal",
    "gamemode creative",
    HOME,
    "tick freeze",
    "scoreboard objectives add grudge dummy",
];
const GRUDGES: &[&str] = &[
    r#"summon pig 6.5 -60 6.5 {NoAI:1b,Silent:1b,UUID:[I;9,9,9,1],Rotation:[0f,0f],Tags:["victim"]}"#,
    r#"summon creeper -6.5 -60 6.5 {NoAI:1b,Silent:1b,UUID:[I;9,9,9,2],Rotation:[0f,0f],Tags:["fuse"]}"#,
    r#"summon zombified_piglin 0.5 -60 3.5 {NoAI:1b,Silent:1b,UUID:[I;9,9,1,1],Rotation:[0f,0f],angry_at:[I;9,9,9,1],anger_end_time:2000000000L,Tags:["piglin"]}"#,
    r#"summon zombified_piglin 2.5 -60 3.5 {NoAI:1b,Silent:1b,UUID:[I;9,9,1,2],Rotation:[0f,0f],angry_at:[I;9,9,9,7],AngerTime:300,Tags:["lost"]}"#,
    r#"summon enderman -2.5 -60 3.5 {NoAI:1b,Silent:1b,UUID:[I;9,9,1,3],Rotation:[0f,0f],angry_at:[I;9,9,9,1],anger_end_time:2000000000L,Tags:["stalker"]}"#,
    r#"summon wolf 4.5 -60 3.5 {NoAI:1b,Silent:1b,UUID:[I;9,9,1,4],Rotation:[0f,0f],angry_at:[I;9,9,9,1],anger_end_time:2000000000L,Tags:["hound"]}"#,
    r#"summon bee 0.5 -58 8.5 {NoAI:1b,Silent:1b,UUID:[I;9,9,1,5],Rotation:[0f,0f],angry_at:[I;9,9,9,1],anger_end_time:2000000000L,Tags:["stinger"]}"#,
    r#"summon polar_bear -4.5 -60 9.5 {NoAI:1b,Silent:1b,UUID:[I;9,9,1,6],Rotation:[0f,0f],angry_at:[I;9,9,9,1],anger_end_time:2000000000L,Tags:["bear"]}"#,
    r#"summon iron_golem 8.5 -60 0.5 {NoAI:1b,Silent:1b,UUID:[I;9,9,1,7],Rotation:[0f,0f],angry_at:[I;9,9,9,2],anger_end_time:2000000000L,Tags:["warden"]}"#,
    r#"summon iron_golem 8.5 -60 10.5 {NoAI:1b,Silent:1b,UUID:[I;9,9,1,8],Rotation:[0f,0f],angry_at:[I;9,9,9,1],anger_end_time:2000000000L,Tags:["keeper"]}"#,
    r#"summon armor_stand -6.5 -60 0.5 {UUID:[I;9,9,9,3],Rotation:[0f,0f]}"#,
    r#"summon armor_stand -8.5 -60 0.5 {UUID:[I;9,9,9,4],Rotation:[0f,0f],Invisible:1b}"#,
    r#"summon zombified_piglin -6.5 -60 -2.5 {NoAI:1b,Silent:1b,UUID:[I;9,9,1,9],Rotation:[0f,0f],angry_at:[I;9,9,9,3],anger_end_time:2000000000L,Tags:["jouster"]}"#,
    r#"summon zombified_piglin -8.5 -60 -2.5 {NoAI:1b,Silent:1b,UUID:[I;9,9,1,10],Rotation:[0f,0f],angry_at:[I;9,9,9,4],anger_end_time:2000000000L,Tags:["shadow"]}"#,
];
const TARGETS: &[&str] = &[
    "execute as @e[tag=piglin] on target run data get entity @s UUID",
    "execute as @e[tag=lost] on target run data get entity @s UUID",
    "execute as @e[tag=stalker] on target run data get entity @s UUID",
    "execute as @e[tag=hound] on target run data get entity @s UUID",
    "execute as @e[tag=stinger] on target run data get entity @s UUID",
    "execute as @e[tag=bear] on target run data get entity @s UUID",
    "execute as @e[tag=warden] on target run data get entity @s UUID",
    "execute as @e[tag=keeper] on target run data get entity @s UUID",
    "execute as @e[tag=jouster] on target run data get entity @s UUID",
    "execute as @e[tag=shadow] on target run data get entity @s UUID",
    "attribute @e[tag=stalker,limit=1] minecraft:movement_speed get",
    "data get entity @e[tag=lost,limit=1] angry_at",
    "data get entity @e[tag=warden,limit=1] angry_at",
];
const CLOCKS: &[&str] = &[
    "execute store result score #now grudge run time query gametime",
    "execute store result score #lost grudge run data get entity @e[tag=lost,limit=1] anger_end_time",
];
const CLOCKS_READ: &[&str] = &[
    "scoreboard players operation #lost grudge -= #now grudge",
    "scoreboard players get #lost grudge",
];
const MERGES: &[&str] = &[
    "data merge entity @e[tag=lost,limit=1] {angry_at:[I;9,9,9,1]}",
    "execute as @e[tag=lost] on target run data get entity @s UUID",
    "data merge entity @e[tag=stalker,limit=1] {angry_at:[I;9,9,9,7]}",
    "execute as @e[tag=stalker] on target run data get entity @s UUID",
    "attribute @e[tag=stalker,limit=1] minecraft:movement_speed get",
    "data merge entity @e[tag=stalker,limit=1] {angry_at:[I;9,9,9,1]}",
    "data get entity @e[tag=stalker,limit=1] anger_end_time",
];
const CALMED: &[&str] = &[
    "data merge entity @e[tag=piglin,limit=1] {angry_at:[I;0,0,0,9],anger_end_time:-1L}",
    "data merge entity @e[tag=lost,limit=1] {angry_at:[I;0,0,0,9],anger_end_time:-1L}",
    "data merge entity @e[tag=stalker,limit=1] {angry_at:[I;0,0,0,9],anger_end_time:-1L}",
    "data merge entity @e[tag=hound,limit=1] {angry_at:[I;0,0,0,9],anger_end_time:-1L}",
    "data merge entity @e[tag=stinger,limit=1] {angry_at:[I;0,0,0,9],anger_end_time:-1L}",
    "data merge entity @e[tag=bear,limit=1] {angry_at:[I;0,0,0,9],anger_end_time:-1L}",
    "data merge entity @e[tag=warden,limit=1] {angry_at:[I;0,0,0,9],anger_end_time:-1L}",
    "data merge entity @e[tag=keeper,limit=1] {angry_at:[I;0,0,0,9],anger_end_time:-1L}",
    "data merge entity @e[tag=jouster,limit=1] {angry_at:[I;0,0,0,9],anger_end_time:-1L}",
    "data merge entity @e[tag=shadow,limit=1] {angry_at:[I;0,0,0,9],anger_end_time:-1L}",
];
const GRUDGES_GONE: &[&str] = &[
    "kill @e[type=!player]",
    "tick unfreeze",
    "scoreboard objectives remove grudge",
];

const FAR_SETUP: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule mob_drops false",
    "difficulty normal",
    "gamemode creative",
    HOME,
    "forceload add 0 320",
];
const FAR_GRUDGES: &[&str] = &[
    r#"summon pig 0.5 -60 320.5 {NoAI:1b,Silent:1b,UUID:[I;9,9,8,1],Tags:["far_victim"]}"#,
    r#"summon pig 5.5 -60 3.5 {NoAI:1b,Silent:1b,UUID:[I;9,9,8,2],Tags:["near_victim"]}"#,
    r#"summon zombified_piglin -3.5 -60 3.5 {NoAI:1b,Silent:1b,PersistenceRequired:1b,UUID:[I;9,9,2,1],angry_at:[I;9,9,8,1],anger_end_time:2000000000L,Tags:["far_piglin"]}"#,
    r#"summon zombified_piglin 2.5 -60 3.5 {NoAI:1b,Silent:1b,PersistenceRequired:1b,UUID:[I;9,9,2,2],angry_at:[I;9,9,8,2],anger_end_time:2000000000L,Tags:["near_piglin"]}"#,
    r#"summon enderman 3.5 -60 6.5 {NoAI:1b,Silent:1b,PersistenceRequired:1b,UUID:[I;9,9,2,3],angry_at:[I;9,9,8,1],anger_end_time:2000000000L,Tags:["far_stalker"]}"#,
];
const FAR_TARGETS: &[&str] = &[
    "execute as @e[tag=far_piglin] on target run data get entity @s UUID",
    "execute as @e[tag=near_piglin] on target run data get entity @s UUID",
    "execute as @e[tag=far_stalker] on target run data get entity @s UUID",
    "attribute @e[tag=far_stalker,limit=1] minecraft:movement_speed get",
];
const STOW: &[&str] = &["tp @s 0.5 -60 300.5 0 0"];
const STOWED: &[&str] = &[
    "execute unless entity @e[tag=far_piglin]",
    "execute if entity @e[tag=far_victim]",
];
const FETCH: &[&str] = &["forceload add -4 3 3 6"];
const FETCHED: &[&str] = &[
    "execute if entity @e[tag=far_piglin]",
    "execute if entity @e[tag=near_piglin]",
    "execute if entity @e[tag=far_stalker]",
    "execute if entity @e[tag=near_victim]",
];
const FAR_GONE: &[&str] = &["kill @e[type=!player]"];
const FAR_RELEASE: &[&str] = &["forceload remove all"];

const FORGIVING: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule mob_drops false",
    "gamerule natural_health_regeneration false",
    "difficulty normal",
    "forceload add -16 -16 15 47",
    HOME,
    r#"summon zombified_piglin 0.5 -60 3.5 {NoAI:1b,Silent:1b,UUID:[I;9,9,3,1],Rotation:[0f,0f],anger_end_time:2000000000L,Tags:["forgiver"]}"#,
    r#"summon enderman -2.5 -60 3.5 {NoAI:1b,Silent:1b,UUID:[I;9,9,3,2],Rotation:[0f,0f],anger_end_time:2000000000L,Tags:["forgiver"]}"#,
    r#"summon zombified_piglin 0.5 -60 40.5 {NoAI:1b,Silent:1b,UUID:[I;9,9,3,3],Rotation:[0f,0f],anger_end_time:2000000000L,Tags:["distant"]}"#,
    "spawnpoint @s 0 -60 200",
    "gamemode survival",
    "execute as @e[tag=forgiver] run data modify entity @s angry_at set from entity Operator UUID",
    "execute as @e[tag=distant] run data modify entity @s angry_at set from entity Operator UUID",
    "execute as @e[tag=forgiver] on target run data get entity @s UUID",
    "execute as @e[tag=distant] on target run data get entity @s UUID",
];
const DEATH: &[&str] = &["kill @s"];
const FORGIVEN: &[&str] = &[
    "gamemode creative",
    "execute as @e[tag=forgiver] run data get entity @s anger_end_time",
    "execute as @e[tag=forgiver] on target run data get entity @s UUID",
    "execute as @e[tag=forgiver] run data get entity @s angry_at",
    "execute as @e[tag=distant] run data get entity @s anger_end_time",
    "execute as @e[tag=distant] on target run data get entity @s UUID",
    "attribute @e[type=enderman,limit=1] minecraft:movement_speed get",
];
const FORGIVING_GONE: &[&str] = &[
    "kill @e[type=!player]",
    "gamerule natural_health_regeneration true",
    HOME,
];
const FORGIVING_RELEASE: &[&str] = &["forceload remove -16 -16 15 47"];

const ACROSS_SETUP: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule mob_drops false",
    "difficulty normal",
    "gamemode survival",
    HOME,
    "tick freeze",
    "forceload add 0 -4",
];
const EXILE_DEATH_TICKS: u64 = 25;
const TO_END: &str = "execute in minecraft:the_end run tp @s 500.5 100 0.5 0 0";
const ACROSS_TARGETS: &[&str] = &[
    "execute as @e[tag=exile] on target run data get entity @s UUID",
    "data get entity @e[tag=exile,limit=1] angry_at",
];
const ACROSS_GONE: &[&str] = &[
    "kill @e[tag=exile]",
    "execute in minecraft:overworld run tp @s 0.5 -60 -6.5 0 0",
    "tick unfreeze",
];
const ACROSS_RELEASE: &[&str] = &["forceload remove 0 -4", "gamemode creative"];

fn exile() -> String {
    let operator = uuid_array(OPERATOR);
    format!(
        r#"execute in minecraft:overworld run summon wolf 0.5 -60 -3.5 {{NoAI:1b,NoGravity:1b,Silent:1b,PersistenceRequired:1b,UUID:[I;9,9,4,1],Rotation:[0f,0f],angry_at:{operator},anger_end_time:2000000000L,Tags:["exile"]}}"#
    )
}

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scattered_scenarios(
        (vanilla, None),
        (ours, None),
        GROUP,
        &[
            (OPERATOR, summoned),
            (OPERATOR, reloaded),
            (OPERATOR, forgiven),
            (OPERATOR, across),
        ],
    )
}

fn summoned(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    session.transcript.attributes_last = true;
    commands::run(session, SETUP);
    commands::run(session, GRUDGES);
    commands::run(session, TARGETS);
    session.transcript.hide_system_chat = true;
    commands::run(session, CLOCKS);
    session.transcript.hide_system_chat = false;
    commands::run(session, CLOCKS_READ);
    commands::run(session, MERGES);
    commands::run(session, CALMED);
    session.transcript.hide_system_chat = true;
    commands::run(session, GRUDGES_GONE);
    session.step("waits for the grudges to die", &[], DYING);
    session.transcript.hide_system_chat = false;
}

fn reloaded(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    commands::run(session, FAR_SETUP);
    commands::run(session, FAR_GRUDGES);
    commands::run(session, FAR_TARGETS);
    session.defer_teleports();
    session.step("/tp far away", &[play::chat_command(STOW[0])], SETTLE);
    session.confirm_teleport();
    session.transcript.confirm_teleports = true;
    session.step("waits for the chunk to unload", &[], UNLOADING);
    commands::run(session, STOWED);
    commands::run(session, FETCH);
    session.step("waits for the chunk to load", &[], UNLOADING);
    commands::run(session, FETCHED);
    commands::run(session, FAR_TARGETS);
    session.transcript.hide_system_chat = true;
    commands::run(session, FAR_GONE);
    session.step("waits for the grudges to die", &[], DYING);
    commands::run(session, FAR_RELEASE);
    session.transcript.hide_system_chat = false;
}

fn forgiven(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    commands::run(session, FORGIVING);
    session.step("/kill @s", &[play::chat_command(DEATH[0])], SETTLE);
    session.step("respawns", &[play::client_command(PERFORM_RESPAWN)], SETTLE);
    commands::run(session, FORGIVEN);
    session.transcript.hide_system_chat = true;
    commands::run(session, FORGIVING_GONE);
    session.step("waits for the grudges to die", &[], DYING);
    commands::run(session, FORGIVING_RELEASE);
    session.transcript.hide_system_chat = false;
}

fn across(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    commands::run(session, ACROSS_SETUP);
    session.step(
        &format!("/{TO_END}"),
        &[play::chat_command(TO_END)],
        UNLOADING,
    );
    commands::run(session, &[exile().as_str()]);
    commands::run(session, ACROSS_TARGETS);
    session.transcript.hide_system_chat = true;
    commands::run(session, &ACROSS_GONE[..1]);
    commands::step_ticks_at_once(session, EXILE_DEATH_TICKS);
    commands::run(session, &ACROSS_GONE[1..]);
    session.step("waits for the exile to die", &[], DYING);
    commands::run(session, ACROSS_RELEASE);
    session.transcript.hide_system_chat = false;
}
