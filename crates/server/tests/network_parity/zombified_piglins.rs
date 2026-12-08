use std::net::SocketAddr;
use std::time::Duration;

use calcite_data::Direction;
use calcite_protocol::play::{self, PlayerAction};

use super::commands::{self, step_ticks_at_once, step_ticks_in_phase, synced_command};
use super::interaction::{MAIN_HAND, Sequence};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scattered_scenarios;

const SETTLE: Duration = Duration::from_millis(1500);

const VOICES: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule mob_drops false",
    "tp @s 0.5 -60 0.5 -90 0",
    "tick freeze",
];
const VOICED: &str =
    r#"summon zombified_piglin 3.5 -60 0.5 {NoAI:1b,Rotation:[90f,0f],Tags:["voiced"]}"#;
const BABY: &str =
    r#"summon zombified_piglin 3.5 -60 3.5 {NoAI:1b,IsBaby:1b,Rotation:[90f,0f],Tags:["baby"]}"#;
const HURTS: &[&str] = &[
    "damage @e[tag=voiced,limit=1] 1 minecraft:generic",
    "damage @e[tag=baby,limit=1] 1 minecraft:generic",
    "damage @e[tag=voiced,limit=1] 4 minecraft:lava",
    "data get entity @e[tag=voiced,limit=1] anger_end_time",
    "execute if entity @e[tag=voiced,nbt={InWaterTime:-1,DrownedConversionTime:-1,CanBreakDoors:0b}]",
    "execute if entity @e[tag=baby,nbt={IsBaby:1b}]",
    "data get entity @e[tag=voiced,limit=1] Health",
];
const KILLS: &[&str] = &["kill @e[type=zombified_piglin]"];
const DYING_TICKS: u64 = 25;

const CELL: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule mob_drops false",
    "difficulty normal",
    "gamerule advance_time false",
    "time set noon",
    "tp @s 0.5 -60 0.5 -90 0",
    "tick freeze",
    "fill 5 -60 -2 11 -56 6 minecraft:glass hollow",
    "fill 5 -60 46 11 -56 50 minecraft:glass hollow",
];
const STRUCK: &str = r#"summon zombified_piglin 8.5 -59 0.5 {UUID:[I;7,7,5,1],Silent:1b,PersistenceRequired:1b,Tags:["struck"],attributes:[{id:"minecraft:movement_speed",base:0.0d}]}"#;
const KIN: &[&str] = &[
    r#"summon zombified_piglin 8.5 -59 4.5 {UUID:[I;7,7,5,2],Silent:1b,PersistenceRequired:1b,Tags:["kin"],attributes:[{id:"minecraft:movement_speed",base:0.0d}]}"#,
    r#"summon zombified_piglin 8.5 -59 48.5 {UUID:[I;7,7,5,3],Silent:1b,PersistenceRequired:1b,Tags:["far"],attributes:[{id:"minecraft:movement_speed",base:0.0d}]}"#,
];
const PROVOKE: &[&str] = &[
    "gamemode survival",
    "damage @e[tag=struck,limit=1] 1 minecraft:player_attack by @s",
];
const ANGER_TICKS: u64 = 6;
const ANGERED: &[&str] = &[
    "data get entity @e[tag=struck,limit=1] angry_at",
    "data get entity @e[tag=kin,limit=1] angry_at",
    "execute if entity @e[tag=far,nbt={anger_end_time:-1L}]",
];
const FORGIVE: &[&str] = &["gamemode creative"];
const CALM_TICKS: u64 = 4;
const CALMED: &[&str] = &[
    "execute if entity @e[tag=struck,nbt={anger_end_time:-1L}]",
    "execute if entity @e[tag=kin,nbt={anger_end_time:-1L}]",
];
const CLEAR: &[&str] = &[
    "execute as @e[type=zombified_piglin] run data merge entity @s {Silent:1b}",
    "kill @e[type=zombified_piglin]",
];

const FAR_PEN: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule mob_drops false",
    "gamerule fire_spread_radius_around_player 0",
    "difficulty normal",
    "tp @s 0.5 -60 0.5 -90 0",
    "tick freeze",
    "forceload add 192 0",
];
const PIG: &str = r#"summon pig 200.5 -60 0.5 {NoAI:1b,Silent:1b,Tags:["struck"]}"#;
const BOLT: &str = "summon minecraft:lightning_bolt 200.5 -60 0.5";
const STRIKE_TICKS: u64 = 4;
const CONVERTED: &[&str] = &[
    "execute unless entity @e[type=pig]",
    "execute if entity @e[type=zombified_piglin,tag=struck,nbt={PersistenceRequired:1b,NoAI:1b,Silent:1b}]",
    "execute if items entity @e[type=zombified_piglin,limit=1] weapon.mainhand #minecraft:piglin_loved",
    "kill @e[type=lightning_bolt]",
];
const RIDDEN: &[&str] = &[
    "gamemode creative",
    "tp @s 205.5 -60 4.5",
    r#"summon pig 205.5 -60 4.5 {NoAI:1b,Silent:1b,UUID:[I;7,7,7,2],Tags:["ridden"]}"#,
    "ride @s mount @e[tag=ridden,limit=1]",
];
const RIDDEN_BOLT: &str = "summon minecraft:lightning_bolt 205.5 -60 4.5";
const RIDING: &[&str] = &[
    "execute as @e[type=zombified_piglin,tag=ridden] on passengers run say rides",
    "kill @e[type=lightning_bolt]",
    "ride @s dismount",
    "tp @s 0.5 -60 0.5 -90 0",
    "item replace entity @e[type=zombified_piglin] weapon.mainhand with air",
    "kill @e[type=zombified_piglin]",
    "forceload remove 192 0",
];
const DISARM: &[&str] = &[
    "item replace entity @e[type=zombified_piglin] weapon.mainhand with air",
    "kill @e[type=zombified_piglin]",
    "forceload remove 192 0",
];

const BEDROOM: &[&str] = &[
    "gamerule random_tick_speed 0",
    "tp @s 0.5 -60 0.5 -90 0",
    "tick freeze",
    "gamemode survival",
    "weather clear",
    "time set 18000",
    "setblock -14 -60 0 red_bed[facing=east,part=foot]",
    "setblock -13 -60 0 red_bed[facing=east,part=head]",
    "setblock -14 -60 2 red_bed[facing=east,part=foot,occupied=true]",
    "setblock -13 -60 2 red_bed[facing=east,part=head,occupied=true]",
    "clear",
    "tp @s -13.1 -59.4375 0.5 -90 0",
];
const BED_FOOT: [i32; 3] = [-14, -60, 0];
const TOP: [f32; 3] = [0.5, 0.5625, 0.5];
const ANY_ENTITY: i32 = 0;
const WATCHER: &str = r#"summon zombified_piglin -9.5 -60 4.5 {UUID:[I;7,7,5,9],NoAI:1b,Silent:1b,Tags:["watcher"],anger_end_time:2000000000L}"#;
const GRUDGE: &str = "data modify entity @e[tag=watcher,limit=1] angry_at set from entity @s UUID";
const FORGET: &str = "data remove entity @e[tag=watcher,limit=1] angry_at";
const UNIVERSAL: &str = "gamerule universal_anger true";
const CALM: &str = "data merge entity @e[tag=watcher,limit=1] {anger_end_time:-1L}";

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scattered_scenarios(
        (vanilla, None),
        (ours, None),
        "zombified-piglins",
        &[
            (OPERATOR, voices),
            (OPERATOR, rest),
            (OPERATOR, anger),
            (OPERATOR, lightning),
            (OPERATOR, ridden),
        ],
    )
}

fn voices(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    commands::run(session, VOICES);
    let summoned = synced_command(session, VOICED, SETTLE);
    commands::run(session, &[BABY]);
    step_ticks_in_phase(session, summoned, 2);
    commands::run(session, HURTS);
    commands::run(session, KILLS);
    step_ticks_in_phase(session, summoned, DYING_TICKS);
}

fn anger(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    session.transcript.mask_mob_heads = true;
    commands::run(session, CELL);
    let summoned = synced_command(session, STRUCK, SETTLE);
    commands::run(session, KIN);
    step_ticks_in_phase(session, summoned, 2);
    commands::run(session, PROVOKE);
    step_ticks_in_phase(session, summoned, ANGER_TICKS);
    commands::run(session, ANGERED);
    commands::run(session, FORGIVE);
    step_ticks_in_phase(session, summoned, CALM_TICKS);
    commands::run(session, CALMED);
    session.transcript.hide_system_chat = true;
    commands::run(session, CLEAR);
    step_ticks_in_phase(session, summoned, DYING_TICKS);
}

fn lightning(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    commands::run(session, FAR_PEN);
    commands::run(session, &[PIG, BOLT]);
    step_ticks_at_once(session, STRIKE_TICKS);
    commands::run(session, CONVERTED);
    session.transcript.hide_system_chat = true;
    commands::run(session, DISARM);
}

fn ridden(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    session.transcript.mask_mob_heads = true;
    session.transcript.mask_equipment = true;
    session.listen("the struck piglin's body fades", SETTLE);
    commands::run(session, FAR_PEN);
    commands::run(session, &RIDDEN[..1]);
    session.until_chunks_settle(
        &format!("/{}", RIDDEN[1]),
        &[play::chat_command(RIDDEN[1])],
        SETTLE,
    );
    commands::run(session, &RIDDEN[2..]);
    commands::run(session, &[RIDDEN_BOLT]);
    step_ticks_at_once(session, STRIKE_TICKS);
    commands::run(session, &RIDING[..1]);
    session.transcript.hide_system_chat = true;
    commands::run(session, &RIDING[1..3]);
    session.defer_teleports();
    session.step(
        &format!("/{}", RIDING[3]),
        &[play::chat_command(RIDING[3])],
        SETTLE,
    );
    session.confirm_teleport();
    session.transcript.confirm_teleports = true;
    commands::run(session, &RIDING[4..]);
}

fn use_bed(session: &mut Session, hand: &Sequence, label: &str) {
    session.step(
        label,
        &[hand.click(MAIN_HAND, BED_FOOT, Direction::Up, TOP)],
        SETTLE,
    );
    session.step(
        "leaves the bed",
        &[play::player_command(ANY_ENTITY, PlayerAction::StopSleeping)],
        SETTLE,
    );
}

fn rest(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    commands::run(session, BEDROOM);
    commands::run(session, &[WATCHER]);
    let hand = Sequence::default();
    use_bed(session, &hand, "lies down by a piglin angry at nobody");
    commands::run(session, &[GRUDGE]);
    use_bed(session, &hand, "lies down by a piglin with a grudge");
    commands::run(session, &[FORGET, UNIVERSAL]);
    use_bed(session, &hand, "lies down by a universally angry piglin");
    commands::run(session, &[CALM]);
    use_bed(session, &hand, "lies down by a calm piglin");
    commands::run(
        session,
        &[
            "gamerule universal_anger false",
            "gamemode creative",
            "kill @e[type=zombified_piglin]",
        ],
    );
    step_ticks_at_once(session, DYING_TICKS);
}
