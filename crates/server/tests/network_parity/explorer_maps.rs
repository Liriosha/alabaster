use std::net::SocketAddr;
use std::time::Duration;

use calcite_data::Direction;
use calcite_data::packets::play::clientbound as play_out;
use calcite_protocol::play::{self, ItemAction};

use super::commands::{run, step_ticks_on_sync};
use super::interaction::{self, MAIN_HAND, Sequence, single};
use super::join::Session;
use super::normalize::hex;
use super::pair::Pair;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;
use super::stepping::synced_step;
use super::waits::STEP;

pub const GROUP: &str = "explorer-maps";
pub const VIEW_DISTANCE: u8 = 2;
const CONSOLE: &[&str] = &[
    "gamerule random_tick_speed 0",
    "setworldspawn 136 200 -56",
    "tick freeze",
    "forceload add 64 -128 207 15",
];
const FORCED_LOADED: &str = "execute if loaded 120 0 -57";
const PASSED: &str = "Test passed";
const ENTITIES: &str = "world/dimensions/minecraft/overworld/entities";

const EYE_LOOK: [f32; 2] = [-90.0, -30.0];
const FRAME_LOOK: [f32; 2] = [0.0, 22.0];
const SYNCS_BEFORE_FLIGHT: u64 = 2;
const EYE_FLIGHT_TICKS: u64 = 40;
const EYE_FLIGHT: Duration = Duration::from_millis(2500);
const EYE_ITEM: &str = r#"tellraw @s {"nbt":"Item","entity":"@e[type=eye_of_ender]"}"#;
const SIDE: [f32; 3] = [0.0, 0.5, 0.5];
const TREASURE: [i32; 3] = [138, 200, -57];
const CAMP: [i32; 3] = [138, 200, -55];
const SETUP: &[&str] = &[
    "gamemode creative",
    "clear",
    "fill 135 199 -58 139 199 -54 stone",
    "tp @s 136.5 200 -55.5 -90 0",
    r#"setblock 138 200 -57 barrel[facing=west]{LootTable:"minecraft:chests/shipwreck_map",LootTableSeed:9L}"#,
    r#"setblock 138 200 -55 chest[facing=west]{LootTable:"minecraft:chests/abandoned_camp_secret_chest",LootTableSeed:5L}"#,
];

const DESTINATIONS: &[&str] = &[
    "clear",
    "loot give @s loot destinations:list",
    "loot give @s loot destinations:single",
    "clear",
];

pub fn set_up(pair: &mut Pair) {
    pair.remove_from_running_worlds(ENTITIES);
    interaction::set_up(pair, CONSOLE);
    pair.run_console_until(FORCED_LOADED, PASSED);
}

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios((vanilla, None), (ours, None), GROUP, &[(OPERATOR, explore)])
}

fn explore(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    run(session, SETUP);
    let hand = Sequence::default();
    open(session, &hand, "opens a shipwreck's map barrel", TREASURE);
    open(
        session,
        &hand,
        "opens an abandoned camp's secret chest",
        CAMP,
    );
    run(session, DESTINATIONS);
    follow_an_eye(session, &hand);
}

fn follow_an_eye(session: &mut Session, hand: &Sequence) {
    run(
        session,
        &[
            "item replace entity @s hotbar.0 with ender_eye 2",
            "setblock 136 199 -52 end_portal_frame[facing=south]",
        ],
    );
    let sync = synced_step(
        session,
        "throws an eye of ender",
        &[hand.use_item(MAIN_HAND, EYE_LOOK)],
        STEP,
    );
    session.step(
        "stops using the eye",
        &[single(ItemAction::ReleaseUseItem)],
        STEP,
    );
    step_ticks_on_sync(session, sync + SYNCS_BEFORE_FLIGHT, EYE_FLIGHT_TICKS);
    session.step("waits for the eye to fly", &[], EYE_FLIGHT);
    run(session, &[EYE_ITEM, "kill @e[type=eye_of_ender]"]);
    session.step(
        "tries the eye on a portal frame",
        &[hand.use_item(MAIN_HAND, FRAME_LOOK)],
        STEP,
    );
}

fn open(session: &mut Session, hand: &Sequence, label: &str, pos: [i32; 3]) {
    session.awaiting(
        label,
        &[hand.click(MAIN_HAND, pos, Direction::West, SIDE)],
        fills,
        STEP,
    );
    let container = session.transcript.container;
    session.step(
        &format!("closes after: {label}"),
        &[play::container_close(container)],
        STEP,
    );
}

fn fills(entry: &str) -> bool {
    entry.starts_with(&hex(&[play_out::CONTAINER_SET_CONTENT as u8]))
}
