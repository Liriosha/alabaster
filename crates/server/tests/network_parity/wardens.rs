use std::net::SocketAddr;
use std::time::Duration;

use calcite_data::Direction;

use super::commands::{self, step_ticks_in_phase, synced_command};
use super::interaction::Sequence;
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scattered_scenarios;
use super::waits::STEP;
use super::warden_minds;

const SETTLE: Duration = Duration::from_millis(1500);
const DYING: Duration = Duration::from_millis(3500);
const DYING_TICKS: u64 = 25;

const LOOK_SETUP: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamemode creative",
    "tp @s 140.5 -60 0.5 -90 0",
    "tick freeze",
];
const STILL: &str = "summon warden 145.5 -60 0.5 {NoAI:1b,Silent:1b,UUID:[I;7,22,1,1],Rotation:[90f,0f],anger:{suspects:[{uuid:[I;7,22,9,9],anger:90}]}}";
const LOOKS: &[&str] = &[
    "data get entity 00000007-0000-0016-0000-000100000001",
    "attribute 00000007-0000-0016-0000-000100000001 minecraft:max_health get",
    "attribute 00000007-0000-0016-0000-000100000001 minecraft:movement_speed get",
    "attribute 00000007-0000-0016-0000-000100000001 minecraft:knockback_resistance get",
    "attribute 00000007-0000-0016-0000-000100000001 minecraft:attack_knockback get",
    "attribute 00000007-0000-0016-0000-000100000001 minecraft:attack_damage get",
    "attribute 00000007-0000-0016-0000-000100000001 minecraft:follow_range base get",
    "damage 00000007-0000-0016-0000-000100000001 4 minecraft:generic",
    "data get entity 00000007-0000-0016-0000-000100000001 Health",
    "data get entity 00000007-0000-0016-0000-000100000001 anger",
];
const CALM: &str =
    "summon warden 145.5 -60 4.5 {NoAI:1b,Silent:1b,UUID:[I;7,22,1,3],Rotation:[90f,0f]}";
const CALM_LOOKS: &[&str] = &["data get entity 00000007-0000-0016-0000-000100000003"];
const DOOMED: &str = "summon warden 145.5 -60 14.5 {NoAI:1b,UUID:[I;7,22,1,2],Rotation:[90f,0f]}";
const LOOTED: &str = r#"summon warden 145.5 -60 9.5 {NoAI:1b,UUID:[I;7,22,1,4],Rotation:[90f,0f],DeathLootTable:"minecraft:entities/warden",DeathLootTableSeed:5L}"#;
const LOOT_BLOW: &[&str] = &[
    "gamerule mob_drops true",
    "damage 00000007-0000-0016-0000-000100000004 1000 minecraft:generic",
];
const BLOWS: &[&str] = &[
    "damage 00000007-0000-0016-0000-000100000002 30 minecraft:player_attack by @s",
    "data get entity 00000007-0000-0016-0000-000100000002 Health",
    "data get entity 00000007-0000-0016-0000-000100000002 anger",
    "gamerule mob_drops false",
    "damage 00000007-0000-0016-0000-000100000002 1000 minecraft:player_attack by @s",
];
const LOOK_CLEAR: &[&str] = &["kill @e[type=warden]", "kill @e[type=item]"];
const UNFREEZE: &[&str] = &["tick unfreeze"];

const SIDE: f32 = 0.5;
const SHRIEKING: Duration = Duration::from_secs(6);
const AGAINST: [i32; 3] = [158, -53, 3];
const ARENA: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule block_drops false",
    "difficulty normal",
    "fill 154 -60 -6 166 -54 6 minecraft:stone",
    "setblock 160 -60 0 minecraft:sculk_shrieker[can_summon=true]",
    "setblock 158 -53 3 minecraft:stone",
    "setblock 160 -53 3 minecraft:sculk_sensor",
    "tp @s 156 -53 3",
    "gamemode survival @s",
    "item replace entity @s weapon.mainhand with stone 64",
];
const WARNINGS: [Direction; 3] = [Direction::North, Direction::South, Direction::West];
const SMOTHERED: &[&str] = &[
    "gamemode creative @s",
    "effect clear @s",
    "execute if entity @e[type=warden]",
];
const ARENA_CLEAR: &[&str] = &[
    "tp @s 150 -60 3",
    "fill 154 -60 -6 166 -52 6 minecraft:air",
    "fill 154 -61 -6 166 -61 6 minecraft:grass_block",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scattered_scenarios(
        (vanilla, None),
        (ours, None),
        "wardens",
        &[
            (OPERATOR, looks),
            (OPERATOR, summon),
            (OPERATOR, warden_minds::digs),
            (OPERATOR, warden_minds::emerges),
            (OPERATOR, warden_minds::rises),
            (OPERATOR, warden_minds::roars),
            (OPERATOR, warden_minds::darkens),
            (OPERATOR, warden_minds::hears),
            (OPERATOR, warden_minds::sniffs),
        ],
    )
}

fn place(session: &mut Session, operator: &Sequence, label: &str, face: Direction) {
    session.step(label, &[operator.place_beside(AGAINST, face, SIDE)], STEP);
}

fn summon(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    let operator = Sequence::default();
    commands::run(session, ARENA);
    session.listen("the arena settles", SHRIEKING);
    for face in WARNINGS {
        place(session, &operator, "places a block the sensor hears", face);
        session.listen("the shrieker warns and replies", SHRIEKING);
        session.listen("the warning cooldown runs out", SHRIEKING);
    }
    place(
        session,
        &operator,
        "places the block that tries to summon",
        Direction::East,
    );
    session.listen(
        "no spot is open, so the shrieker replies instead",
        SHRIEKING,
    );
    commands::run(session, SMOTHERED);
    commands::run(session, ARENA_CLEAR);
    session.listen("the arena clears", SHRIEKING);
}

fn looks(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    commands::run(session, LOOK_SETUP);
    let summoned = synced_command(session, STILL, SETTLE);
    step_ticks_in_phase(session, summoned, 5);
    commands::run(session, LOOKS);
    let calm = synced_command(session, CALM, SETTLE);
    step_ticks_in_phase(session, calm, 2);
    commands::run(session, CALM_LOOKS);
    let doomed = synced_command(session, DOOMED, SETTLE);
    step_ticks_in_phase(session, doomed, 5);
    commands::run(session, BLOWS);
    step_ticks_in_phase(session, doomed, DYING_TICKS);
    let looted = synced_command(session, LOOTED, SETTLE);
    step_ticks_in_phase(session, looted, 5);
    commands::run(session, LOOT_BLOW);
    step_ticks_in_phase(session, looted, DYING_TICKS);
    commands::run(session, LOOK_CLEAR);
    commands::run(session, UNFREEZE);
    session.step("waits for the wardens to die", &[], DYING);
}
