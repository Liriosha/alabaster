use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play;

use super::commands;
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scattered_scenarios;
use super::sight::punch;
use super::spawned::type_id;
use super::waits::STEP;

const SETTLE: Duration = Duration::from_millis(1500);
const SLIDE_TICKS: u64 = 10;
const DEATH_TICKS: u64 = 25;
const SYNCS_BEFORE_SLIDE: u64 = 4;
const MANNEQUIN: &str = "minecraft:mannequin";
const SAVED: &[&str] = &[
    "profile",
    "hidden_layers",
    "main_hand",
    "pose",
    "immovable",
    "description",
    "hide_description",
    "Health",
    "Pos",
];

const SETUP: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamemode survival",
    "tp @s 3.5 -60 9.5 180 0",
    "tick freeze",
];

const SUMMONS: &[(&str, &str)] = &[
    (
        "plain",
        r#"summon minecraft:mannequin 1.5 -60 6.5 {Rotation:[0f,0f],UUID:[I;7,7,7,1],Tags:["plain"],Silent:1b}"#,
    ),
    (
        "dressed",
        r#"summon minecraft:mannequin 2.5 -60 6.5 {Rotation:[0f,0f],UUID:[I;7,7,7,2],Tags:["dressed"],Silent:1b,profile:{name:"Notch"},hidden_layers:["hat","cape","wings"],main_hand:"left",pose:"crouching",immovable:1b,description:"Shopkeeper"}"#,
    ),
    (
        "hidden",
        r#"summon minecraft:mannequin 5.5 -60 6.5 {Rotation:[0f,0f],UUID:[I;7,7,7,3],Tags:["hidden"],Silent:1b,profile:"Steve",hide_description:1b,pose:"dying",main_hand:"up",hidden_layers:"hat"}"#,
    ),
    (
        "full",
        r#"summon minecraft:mannequin 6.5 -60 6.5 {Rotation:[0f,0f],UUID:[I;7,7,7,4],Tags:["full"],Silent:1b,profile:{id:[I;1,2,3,4],name:"Abc",properties:[{name:"textures",value:"e30="}],model:"slim"},pose:"sleeping",description:{translate:"entity.minecraft.mannequin.label"}}"#,
    ),
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scattered_scenarios(
        (vanilla, None),
        (ours, None),
        "mannequins",
        &[(OPERATOR, mannequins)],
    )
}

fn run(session: &mut Session, command: &str) {
    commands::run(session, &[command]);
}

fn last_mannequin(session: &Session) -> i32 {
    let kind = type_id(MANNEQUIN);
    session
        .transcript
        .spawned
        .iter()
        .rev()
        .find(|(_, spawned)| *spawned == kind)
        .map(|(id, _)| *id)
        .expect("a mannequin was summoned")
}

fn show_saved(session: &mut Session, tag: &str) {
    for key in SAVED {
        run(
            session,
            &format!(r#"tellraw @s {{"nbt":"{key}","entity":"@e[tag={tag},limit=1]"}}"#),
        );
    }
}

fn mannequins(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    for command in SETUP {
        run(session, command);
    }
    let mut ids = Vec::new();
    for (tag, summon) in SUMMONS {
        commands::synced_command(session, summon, STEP);
        ids.push(last_mannequin(session));
        show_saved(session, tag);
    }
    run(session, "fetchprofile entity @e[tag=dressed,limit=1]");
    run(session, "fetchprofile entity @e[tag=full,limit=1]");
    run(
        session,
        r#"data merge entity @e[tag=hidden,limit=1] {pose:"swimming",hide_description:0b,immovable:1b}"#,
    );
    show_saved(session, "hidden");
    run(session, "damage @e[tag=plain,limit=1] 3 minecraft:generic");
    show_saved(session, "plain");
    session.step(
        "hits the immovable mannequin",
        &[play::attack(ids[1]), punch()],
        SETTLE,
    );
    sliding(session);
    run(session, "kill @e[tag=dressed]");
    run(session, "save-all");
    commands::step_ticks_on_sync(session, session.transcript.time_syncs + 1, DEATH_TICKS);
    run(session, "kill @e[type=mannequin]");
    commands::step_ticks_on_sync(session, session.transcript.time_syncs + 1, DEATH_TICKS);
    run(session, "tick unfreeze");
}

fn sliding(session: &mut Session) {
    let sync = commands::synced_command(
        session,
        r#"summon minecraft:mannequin 3.5 -60 7.5 {Rotation:[0f,0f],UUID:[I;7,7,7,5],Tags:["target"],Silent:1b}"#,
        STEP,
    );
    let target = last_mannequin(session);
    session.step(
        "knocks a mannequin back",
        &[play::attack(target), punch()],
        SETTLE,
    );
    commands::step_ticks_on_sync(session, sync + SYNCS_BEFORE_SLIDE, SLIDE_TICKS);
    show_saved(session, "target");
    show_saved(session, "dressed");
}
