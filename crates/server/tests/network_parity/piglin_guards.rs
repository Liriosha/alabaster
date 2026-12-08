use std::time::Duration;

use calcite_data::Direction;
use calcite_protocol::play;

use super::commands::{self, step_ticks_in_phase, synced_command};
use super::interaction::{MAIN_HAND, Sequence};
use super::join::Session;
use super::sight::punch;
use super::spawned::{last_spawned, type_id};

const SETTLE: Duration = Duration::from_millis(1500);
const PIGLIN: &str = "minecraft:piglin";
const CHEST: [i32; 3] = [2, -60, 0];
const GOLD: [i32; 3] = [2, -60, -2];
const TOP: [f32; 3] = [0.5, 1.0, 0.5];

const YARD: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule mob_drops false",
    "gamerule block_drops false",
    "difficulty normal",
    "gamerule advance_time false",
    "time set noon",
    "tp @s 0.5 -60 0.5 -90 0",
    "gamemode survival",
    "item replace entity @s armor.head with minecraft:golden_helmet",
    "attribute @s minecraft:block_break_speed base set 1000",
    "setblock 2 -60 0 minecraft:chest[facing=west]",
    "setblock 2 -60 -2 minecraft:gold_block",
    "fill 6 -61 5 9 -57 8 minecraft:glass hollow",
    "tick freeze",
];
const WATCHER: &str = r#"summon piglin 3.5 -60 3.5 {UUID:[I;7,7,9,11],Silent:1b,PersistenceRequired:1b,Tags:["watcher"],attributes:[{id:"minecraft:movement_speed",base:0.0d}]}"#;
const PENNED: &[&str] = &[
    r#"summon piglin 7.5 -60 6.5 {UUID:[I;7,7,9,12],Silent:1b,PersistenceRequired:1b,Tags:["blind"],attributes:[{id:"minecraft:movement_speed",base:0.0d}]}"#,
    r#"summon piglin 3.5 -60 -3.5 {UUID:[I;7,7,9,13],NoAI:1b,Silent:1b,PersistenceRequired:1b,Tags:["numb"]}"#,
];
const WARM_UP: u64 = 41;
const OPENED: &[&str] = &[
    "data get entity @e[tag=watcher,limit=1] Brain",
    "data get entity @e[tag=blind,limit=1] Brain",
];
const BROKEN: &[&str] = &[
    "data get entity @e[tag=watcher,limit=1] Brain",
    "data get entity @e[tag=blind,limit=1] Brain",
];
const STRUCK: &[&str] = &["data get entity @e[tag=numb,limit=1] Brain"];
const GONE: &[&str] = &[
    "gamemode creative",
    "kill @e[type=piglin]",
    "fill 6 -61 5 9 -57 8 minecraft:air",
    "setblock 2 -60 0 minecraft:air",
    "item replace entity @s armor.head with minecraft:air",
    "attribute @s minecraft:block_break_speed base reset",
];
const DYING_TICKS: u64 = 25;
const THAW: &[&str] = &["tick unfreeze"];

pub fn guards(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    session.transcript.mask_mob_heads = true;
    session.transcript.hidden_mover_kinds.push(type_id(PIGLIN));
    let hand = Sequence::default();
    commands::run(session, YARD);
    let summoned = synced_command(session, WATCHER, SETTLE);
    commands::run(session, PENNED);
    let numb = last_spawned(session, PIGLIN);
    step_ticks_in_phase(session, summoned, WARM_UP);
    session.step(
        "opens the guarded chest",
        &[hand.click(MAIN_HAND, CHEST, Direction::Up, TOP)],
        SETTLE,
    );
    commands::run(session, OPENED);
    let container = session.transcript.container;
    session.step(
        "closes the chest",
        &[play::container_close(container)],
        SETTLE,
    );
    session.step("breaks the guarded gold block", &[hand.start(GOLD)], SETTLE);
    commands::run(session, BROKEN);
    session.step(
        "strikes the piglin without a mind",
        &[play::attack(numb), punch()],
        SETTLE,
    );
    commands::run(session, STRUCK);
    session.transcript.hide_system_chat = true;
    commands::run(session, GONE);
    step_ticks_in_phase(session, summoned, DYING_TICKS);
    commands::run(session, THAW);
}
