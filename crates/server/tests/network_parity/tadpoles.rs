use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play;

use super::commands::{self, command_in_phase, step_ticks_in_phase, synced_command};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scattered_scenarios;
use super::spawned::type_id;

const SETTLE: Duration = Duration::from_millis(1500);
const TADPOLE: &str = "minecraft:tadpole";
const POND: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamemode creative",
    "tp @s 20.5 -60 0.5 -90 0",
    "tick freeze",
    "fill 22 -61 -3 26 -61 3 minecraft:water",
];
const GROWER: &str =
    r#"summon tadpole 23.5 -61 0.5 {NoAI:1b,Age:23990,Rotation:[0f,0f],Tags:["grower"]}"#;
const SCHOOL: &[&str] = &[
    r#"summon tadpole 23.5 -61 -1.5 {NoAI:1b,Age:23999,AgeLocked:1b,Rotation:[0f,0f],Tags:["locked"]}"#,
    r#"summon tadpole 23.5 -61 2.5 {NoAI:1b,Rotation:[0f,0f],Tags:["fed"]}"#,
    r#"summon tadpole 25.5 -61 0.5 {NoAI:1b,Age:1234,CustomName:"Polly",Rotation:[0f,0f],Tags:["bucketed"]}"#,
    r#"summon tadpole 25.5 -61 -1.5 {NoAI:1b,Age:500,Rotation:[0f,0f],Tags:["gilded"]}"#,
];
const SLIME: &str = "item replace entity @s weapon.mainhand with minecraft:slime_ball 4";
const WATER_BUCKET: &str = "item replace entity @s weapon.mainhand with minecraft:water_bucket";
const BUCKET_CHECK: &str = "data get entity @s SelectedItem";
const DANDELION: &str = "item replace entity @s weapon.mainhand with minecraft:golden_dandelion 4";
const GROW_TICKS: u64 = 12;
const RECORDS: &[&str] = &[
    "execute if entity @e[type=tadpole,tag=fed,nbt={Age:2400}]",
    "execute if entity @e[type=tadpole,tag=grower]",
    "execute if entity @e[type=frog,nbt={NoAI:1b,PersistenceRequired:1b}]",
    r#"execute if entity @e[type=frog,nbt={variant:"minecraft:temperate"}]"#,
    "execute if entity @e[type=tadpole,tag=gilded,nbt={Age:0,AgeLocked:1b,PersistenceRequired:1b}]",
    "execute if entity @e[type=tadpole,tag=locked,nbt={Age:0,AgeLocked:0b}]",
    "execute if entity @e[type=tadpole,tag=bucketed]",
];
const OLD: &str = r#"summon tadpole 23.5 -61 0.5 {NoAI:1b,Age:24000,Pos:[25.5d,-61.0d,2.5d],Rotation:[0f,0f],Tags:["old"]}"#;
const AGING: &str = r#"summon tadpole 24.5 -61 2.5 {NoAI:1b,Rotation:[0f,0f],Tags:["aging"]}"#;
const AGED: &str = "data merge entity @e[tag=aging,limit=1] {Age:30000}";
const GROWN: &[&str] = &[
    "execute if entity @e[type=frog,tag=old,x=25,y=-62,z=2,dx=1,dy=2,dz=1]",
    "execute if entity @e[type=tadpole,tag=old]",
    "execute if entity @e[type=frog,tag=aging]",
    "execute if entity @e[type=tadpole,tag=aging]",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scattered_scenarios(
        (vanilla, None),
        (ours, None),
        "tadpoles",
        &[(OPERATOR, grow)],
    )
}

fn tadpole_ids(session: &Session) -> Vec<i32> {
    let kind = type_id(TADPOLE);
    session
        .transcript
        .spawned
        .iter()
        .filter(|(_, spawned)| *spawned == kind)
        .map(|(id, _)| *id)
        .collect()
}

fn touch(target: i32) -> Vec<u8> {
    play::interact(&play::InteractRequest {
        entity: target,
        hand: 0,
        location: [0.0, 0.1, 0.0],
        secondary: false,
    })
}

fn grow(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    commands::run(session, POND);
    let summoned = synced_command(session, GROWER, SETTLE);
    for summon in SCHOOL {
        command_in_phase(session, summoned, summon, SETTLE);
    }
    let [_, locked, fed, bucketed, gilded] = tadpole_ids(session)[..] else {
        panic!("five tadpoles were summoned");
    };
    commands::run(session, &[SLIME]);
    session.step("feeds a tadpole a slime ball", &[touch(fed)], SETTLE);
    session.step("can't feed an age-locked tadpole", &[touch(locked)], SETTLE);
    commands::run(session, &[WATER_BUCKET]);
    session.step("scoops a named tadpole", &[touch(bucketed)], SETTLE);
    commands::run(session, &[BUCKET_CHECK]);
    step_ticks_in_phase(session, summoned, GROW_TICKS);
    commands::run(session, &[DANDELION]);
    session.step("locks a tadpole's age", &[touch(gilded)], SETTLE);
    session.step(
        "can't lock it again while it sparkles",
        &[touch(gilded)],
        SETTLE,
    );
    session.step("unlocks a locked tadpole", &[touch(locked)], SETTLE);
    commands::run(session, RECORDS);
    command_in_phase(session, summoned, OLD, SETTLE);
    command_in_phase(session, summoned, AGING, SETTLE);
    commands::run(session, &[AGED]);
    commands::run(session, GROWN);
}
