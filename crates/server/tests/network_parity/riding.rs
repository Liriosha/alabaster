use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play;

use super::commands::run;
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;

const SETTLE: Duration = Duration::from_millis(1500);
const DESPAWN: Duration = Duration::from_millis(3000);

const RIDES: &[&str] = &[
    r#"summon item ~2 ~ ~2 {Item:{id:"minecraft:stone"},Age:5960s,Passengers:[{id:"minecraft:item",Item:{id:"minecraft:dirt"},Age:5990s}]}"#,
    r#"summon item ~-2 ~2 ~2 {Item:{id:"minecraft:sand"},Age:5980s,Passengers:[{id:"minecraft:item",Item:{id:"minecraft:apple"},Age:5965s}]}"#,
    r#"summon item ~-9 ~1 ~-9 {Item:{id:"minecraft:stick"},NoGravity:1b,Age:-32768s,PickupDelay:32767s,Rotation:[30f,0f],Passengers:[{id:"minecraft:experience_orb",Value:3,NoGravity:1b,Passengers:[{id:"minecraft:item",Item:{id:"minecraft:bone"},NoGravity:1b,Age:-32768s,PickupDelay:32767s,UUID:[I;5,6,7,8]}]},{id:"minecraft:item",Item:{id:"minecraft:feather"},NoGravity:1b,Age:-32768s,PickupDelay:32767s}]}"#,
];
const ANSWERED: &[&str] = &[
    r#"summon item ~2 ~ ~-2 {Item:{id:"minecraft:clay_ball"},Passengers:[{id:"minecraft:item",Item:{id:"minecraft:flint"},UUID:[I;5,6,7,8]}]}"#,
    r#"summon item ~2 ~3 ~-2 {Item:{id:"minecraft:brick"},Age:5990s,Passengers:[{id:"minecraft:nothing"},{Item:{id:"minecraft:egg"}}]}"#,
];

const CARRIED: &[&str] = &[
    "tick freeze",
    "gamerule mob_drops false",
    r#"summon pig 30.5 -60 0.5 {NoAI:1b,Silent:1b,Tags:["mount"],Rotation:[0f,0f],Passengers:[{id:"minecraft:chicken",NoAI:1b,Silent:1b,Tags:["rider"],Rotation:[30f,10f],Passengers:[{id:"minecraft:armor_stand",Tags:["top"],Rotation:[60f,0f]}]}]}"#,
    "tp @e[tag=mount] 34.5 -60 4.5 90 0",
    "data get entity @e[tag=rider,limit=1] Pos",
    "data get entity @e[tag=rider,limit=1] Rotation",
    "data get entity @e[tag=top,limit=1] Pos",
    "data get entity @e[tag=top,limit=1] Rotation",
    "tp @e[tag=mount] ~2 ~ ~1 ~10 ~",
    "data get entity @e[tag=rider,limit=1] Pos",
    "data get entity @e[tag=rider,limit=1] Rotation",
    "data get entity @e[tag=top,limit=1] Pos",
    r#"summon pig 40.5 -60 0.5 {NoAI:1b,Silent:1b,UUID:[I;7,7,7,1],Tags:["steed"],Rotation:[0f,0f]}"#,
    "ride @s mount @e[tag=steed,limit=1]",
    "tp @e[tag=steed] 42.5 -60 2.5 45 0",
    "data get entity @s Pos",
    "ride @s dismount",
    "kill @e[type=!player,x=20,y=-64,z=-10,dx=30,dy=10,dz=20]",
    "tick unfreeze",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        "riding",
        &[(OPERATOR, ride), (OPERATOR, carry)],
    )
}

fn carry(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    run(session, CARRIED);
    session.listen("the carried mobs die", SETTLE);
}

fn ride(session: &mut Session) {
    for command in RIDES {
        session.step(
            &format!("/{command}"),
            &[play::chat_command(command)],
            SETTLE,
        );
    }
    run(session, ANSWERED);
    session.listen("the last items despawn", DESPAWN);
}
