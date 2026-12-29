use std::net::SocketAddr;

use super::commands;
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scattered_scenarios;
use super::waits::STEP;

const SLIDE_TICKS: u64 = 20;

const SETUP: &[&str] = &[
    "gamerule random_tick_speed 0",
    "tp @s 0.5 -60 0.5 90 0",
    "worldborder center 0 0",
    "worldborder set 10",
    "tick freeze",
];
const MOVERS: &[&str] = &[
    r#"summon minecraft:item 3.5 -60 2.5 {Item:{id:"minecraft:apple",count:1},Motion:[1.5d,0.0d,0.0d],PickupDelay:32767s,UUID:[I;8,8,8,1],Tags:["slid"]}"#,
    r#"summon minecraft:armor_stand 2.5 -60 -2.5 {Motion:[0.0d,0.0d,-2.0d],Rotation:[0f,0f],Silent:1b,UUID:[I;8,8,8,2],Tags:["slid"]}"#,
    r#"summon minecraft:minecart -2.5 -60 0.5 {Motion:[-2.0d,0.0d,0.0d],Rotation:[0f,0f],UUID:[I;8,8,8,3],Tags:["slid"]}"#,
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scattered_scenarios(
        (vanilla, None),
        (ours, None),
        "border_collisions",
        &[(OPERATOR, border)],
    )
}

fn run(session: &mut Session, command: &str) {
    commands::run(session, &[command]);
}

fn border(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    for command in SETUP {
        run(session, command);
    }
    for mover in MOVERS {
        commands::synced_command(session, mover, STEP);
    }
    commands::step_ticks_on_sync(session, session.transcript.time_syncs + 1, SLIDE_TICKS);
    for index in 1..=MOVERS.len() {
        run(
            session,
            &format!(
                r#"tellraw @s {{"nbt":"Pos","entity":"@e[nbt={{UUID:[I;8,8,8,{index}]}},limit=1]"}}"#
            ),
        );
    }
    run(session, "kill @e[tag=slid]");
    run(session, "kill @e[type=item]");
    run(session, "worldborder set 59999968");
    run(session, "tick unfreeze");
}
