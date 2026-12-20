use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play;

use super::commands::{run, step_ticks_at_once};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;
use super::spawned::type_id;

const SETTLE: Duration = Duration::from_millis(1500);
const CLAIM: Duration = Duration::from_millis(4000);
const OMEN_END: Duration = Duration::from_millis(2500);
const ARENA: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule mob_drops false",
    "gamerule spawn_mobs false",
    "difficulty normal",
    "gamemode creative",
    "effect give @s minecraft:saturation 1 20 true",
    "time set 1000",
    "gamerule advance_time false",
    "fill -12 40 -12 12 40 12 minecraft:glass",
    "fill 2 40 -2 6 44 2 minecraft:glass hollow",
    "setblock 3 41 0 minecraft:red_bed[part=foot,facing=east]",
    "tp @s 0.5 41 0.5 -90 0",
];
const VILLAGER: &str = "minecraft:villager";
const SETTLER: &[&str] =
    &[r#"summon villager 5.5 41 0.5 {Silent:1b,UUID:[I;7,7,6,2],Tags:["settler"]}"#];
const HEAD: &str = "setblock 4 41 0 minecraft:red_bed[part=head,facing=east]";
const SETTLED: &[&str] = &[
    "data merge entity @e[tag=settler,limit=1] {NoAI:1b}",
    r#"execute if entity @e[tag=settler,nbt={Brain:{memories:{"minecraft:home":{}}}}]"#,
];
const BAD_OMEN: &[&str] = &[
    "effect give @s minecraft:raid_omen 100 0",
    "effect give @s minecraft:bad_omen 30 0",
];
const SHORT_OMEN: &[&str] = &[
    "data get entity @s raid_omen_position",
    "effect clear @s minecraft:raid_omen",
    "effect give @s minecraft:raid_omen 1 0",
];
const FREEZE: &[&str] = &["tick freeze"];
const FIRST_TICKS: u64 = 3;
const RULE_OFF: &[&str] = &["gamerule raids false"];
const RULE_BACK: &[&str] = &["gamerule raids true"];
const PEACEFUL: &[&str] = &["difficulty peaceful"];
const NORMAL: &[&str] = &["difficulty normal"];
const CAPTAIN: &str = r#"summon pillager 0.5 41 6.5 {NoAI:1b,Silent:1b,PersistenceRequired:1b,UUID:[I;7,7,6,3],Rotation:[0f,0f],PatrolLeader:1b,Wave:2,RaidId:4,CanJoinRaid:1b}"#;
const STRAY: &str = r#"summon vindicator 0.5 41 -6.5 {NoAI:1b,Silent:1b,PersistenceRequired:1b,UUID:[I;7,7,6,4],Rotation:[0f,0f],Wave:1,RaidId:9}"#;
const LOOKS: &[&str] = &[
    "data get entity 00000007-0000-0007-0000-000600000003 RaidId",
    "data get entity 00000007-0000-0007-0000-000600000003 Wave",
    "data get entity 00000007-0000-0007-0000-000600000003 equipment",
    "data get entity 00000007-0000-0007-0000-000600000003 drop_chances",
    "data get entity 00000007-0000-0007-0000-000600000004 RaidId",
];
const MEMBER_TICKS: u64 = 45;
const RECRUIT: &[&str] = &[
    r#"summon pillager 6.5 41 6.5 {NoAI:1b,Silent:1b,PersistenceRequired:1b,UUID:[I;7,7,6,6],Rotation:[0f,0f],Wave:2}"#,
    "data get entity 00000007-0000-0007-0000-000600000006 RaidId",
    "data merge entity 00000007-0000-0007-0000-000600000006 {RaidId:4}",
    "data get entity 00000007-0000-0007-0000-000600000006 RaidId",
    "data merge entity 00000007-0000-0007-0000-000600000006 {RaidId:9}",
    "data get entity 00000007-0000-0007-0000-000600000006 RaidId",
    "data merge entity 00000007-0000-0007-0000-000600000006 {RaidId:4,PatrolLeader:1b}",
    "data get entity 00000007-0000-0007-0000-000600000006 RaidId",
    "data get entity 00000007-0000-0007-0000-000600000006 equipment",
];
const RECRUIT_TICKS: u64 = 5;
const KILL_CAPTAIN: &[&str] = &[
    "kill 00000007-0000-0007-0000-000600000006",
    "kill 00000007-0000-0007-0000-000600000003",
    "kill 00000007-0000-0007-0000-000600000004",
];
const COUNTDOWN_TICKS: u64 = 320;
const BELL: &[&str] = &[
    "setblock 0 41 -4 minecraft:bell",
    r#"summon pillager 0.5 41 -9.5 {NoAI:1b,Silent:1b,PersistenceRequired:1b,UUID:[I;7,7,6,5],Rotation:[0f,0f]}"#,
];
const RING: &[&str] = &["setblock 0 42 -4 minecraft:redstone_block"];
const BELL_STEPS: [u64; 6] = [4, 1, 39, 1, 58, 4];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios((vanilla, None), (ours, None), "raids", &[(OPERATOR, raids)])
}

fn settle(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    session
        .transcript
        .hidden_mover_kinds
        .push(type_id(VILLAGER));
    run(session, ARENA);
    run(session, SETTLER);
    wait(session, "lets the villager settle", SETTLE);
    session.step(
        "finishes the bed for the villager to claim",
        &[play::chat_command(HEAD)],
        CLAIM,
    );
    run(session, SETTLED);
}

fn wait(session: &mut Session, label: &str, time: Duration) {
    session.step(label, &[play::client_tick_end()], time);
}

fn omen(session: &mut Session, label: &str) {
    run(session, BAD_OMEN);
    wait(session, "turns the bad omen", SETTLE);
    run(session, SHORT_OMEN);
    wait(session, label, OMEN_END);
}

fn raids(session: &mut Session) {
    settle(session);
    run(session, FREEZE);
    omen(session, "starts a raid when the raid omen runs out");
    step_ticks_at_once(session, FIRST_TICKS);
    run(session, RULE_OFF);
    step_ticks_at_once(session, 1);
    omen(session, "keeps the raid omen from starting a raid");
    step_ticks_at_once(session, 1);
    run(session, RULE_BACK);
    omen(session, "starts a second raid");
    step_ticks_at_once(session, FIRST_TICKS);
    run(session, PEACEFUL);
    step_ticks_at_once(session, 2);
    run(session, NORMAL);
    omen(session, "starts a third raid");
    step_ticks_at_once(session, FIRST_TICKS);
    run(session, &[CAPTAIN, STRAY]);
    run(session, LOOKS);
    step_ticks_at_once(session, MEMBER_TICKS);
    run(session, RECRUIT);
    step_ticks_at_once(session, RECRUIT_TICKS);
    run(session, KILL_CAPTAIN);
    step_ticks_at_once(session, COUNTDOWN_TICKS);
    run(session, BELL);
    run(session, RING);
    for ticks in BELL_STEPS {
        step_ticks_at_once(session, ticks);
    }
}
