use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play;

use super::commands;
use super::join::Session;
use super::players::{OPERATOR, uuid_array};
use super::scenario::compare_scenarios;

pub const GROUP: &str = "far-owners";
const ARRIVAL: Duration = Duration::from_secs(3);
const WAIT: Duration = Duration::from_millis(1500);
const PEN: &[&str] = &[
    "gamerule mob_drops false",
    "execute in minecraft:the_end run forceload add 192 0 207 31",
    "execute in minecraft:the_end run fill 194 61 -3 206 63 11 minecraft:obsidian",
    "execute in minecraft:the_end run fill 196 127 16 204 127 24 minecraft:stone",
    "execute in minecraft:the_end run fill 199 63 29 201 65 31 minecraft:glass",
    "execute in minecraft:the_end run setblock 200 65 30 minecraft:air",
    "execute in minecraft:the_end run setblock 200 64 30 minecraft:water",
    r#"execute in minecraft:the_end run summon pig 200.5 64 6.5 {NoAI:1b,Silent:1b,Tags:["blasted"],Health:1000f,attributes:[{id:"minecraft:max_health",base:1000d}]}"#,
    "fill 196 127 16 204 127 24 minecraft:stone",
];
const AWAY: &str = "tp @s 200.5 128 20.5";
const LOOKS: &[&str] = &[
    "data get entity @e[tag=blasted,limit=1] last_hurt_by_player",
    "kill @e[tag=blasted]",
    "execute in minecraft:the_end if entity @e[tag=stray,x=196,y=127,z=16,dx=8,dy=3,dz=8]",
    "kill @e[tag=stray]",
];
const HOME: &str = "tp @s 0.5 -60 0.5";
const UNLOAD: &[&str] = &[
    "execute in minecraft:the_end run forceload remove 192 0 207 31",
    "gamerule mob_drops true",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios((vanilla, None), (ours, None), GROUP, &[(OPERATOR, far)])
}

fn far(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    commands::run(session, PEN);
    session.step("/tp to the floor", &[play::chat_command(AWAY)], ARRIVAL);
    let owner = uuid_array(OPERATOR);
    let wolf = format!(
        r#"execute in minecraft:the_end run summon wolf 200.5 64 30.5 {{Silent:1b,PersistenceRequired:1b,Tags:["stray"],UUID:[I;1,2,3,4],Owner:{owner}}}"#
    );
    let tnt = format!(
        "execute in minecraft:the_end run summon tnt 200.5 64 3.5 {{fuse:1,owner:{owner}}}"
    );
    commands::run(session, &[wolf.as_str(), tnt.as_str()]);
    session.step("waits for the wolf and the blast", &[], WAIT);
    commands::run(session, LOOKS);
    session.step("/tp home", &[play::chat_command(HOME)], ARRIVAL);
    commands::run(session, UNLOAD);
}
