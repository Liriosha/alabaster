use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play;

use super::join::{KEPT_INTERSECTIONS, SORTED_VALUES, Session};
use super::players::OPERATOR;
use super::scenario::compare_scenarios;
use super::sight::short_view;

pub const GROUP: &str = "debug-values";
pub const GUEST: &str = "Onlooker";
const SETTLE: Duration = Duration::from_millis(1500);
const SUBSCRIPTIONS: &str = "minecraft:debug_subscription";
const RAIDS: &str = "minecraft:raids";
const TICK_TIME: &str = "minecraft:dedicated_server_tick_time";
const BEE_HIVES: &str = "minecraft:bee_hives";
const PLACES_A_HIVE: &str = "setblock ~2 ~1 ~ beehive[honey_level=3]";
const BREAKS_THE_HIVE: &str = "setblock ~2 ~1 ~ air";
const AWAY: &str = "tp @s 400.5 ~ 400.5";
const POIS: &str = "minecraft:pois";
const VILLAGE_SECTIONS: &str = "minecraft:village_sections";
const PLACES_A_BELL: &str = "setblock ~2 ~1 ~ bell";
const GAME_EVENTS: &str = "minecraft:game_events";
const NEIGHBOR_UPDATES: &str = "minecraft:neighbor_updates";
const PLACES_A_CATALYST: &str = "setblock ~2 ~1 ~2 sculk_catalyst";
const PLACES_GLASS: &str = "setblock ~3 ~1 ~2 glass";
const DESTROYS_THE_GLASS: &str = "setblock ~3 ~1 ~2 air destroy";
const GAME_EVENT_LISTENERS: &str = "minecraft:game_event_listeners";
const PLACES_A_SENSOR: &str = "setblock ~-2 ~1 ~2 sculk_sensor";
const SUMMONS_AN_ALLAY: &str = "summon allay ~ ~1 ~-3 {NoAI:1b,Silent:1b}";
const BLOCK_INTERSECTIONS: &str = "minecraft:entity_block_intersections";
const PLACES_A_COBWEB: &str = "setblock ~ ~1 ~ cobweb";

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios(
        (vanilla, None),
        (ours, None),
        GROUP,
        &[(OPERATOR, subscribes), (GUEST, asks_in_vain)],
    )
}

fn raids() -> i32 {
    subscription(RAIDS)
}

pub fn subscription(name: &str) -> i32 {
    let registry =
        calcite_data::registry(SUBSCRIPTIONS).expect("debug subscriptions are a registry");
    registry.id_of(name).expect("a known debug subscription") as i32
}

fn value_prefixes() -> [String; 4] {
    let chunk = play::debug_chunk_value((0, 0), raids(), None);
    let block = play::debug_block_value([0; 3], raids(), None);
    let entity = play::debug_entity_value(0, raids(), None);
    let event = play::debug_event(raids(), &[]);
    [chunk[0], block[0], entity[0], event[0]].map(|id| format!("{id:02x}"))
}

pub fn step_with_sorted_values(session: &mut Session, name: &str, packets: &[Vec<u8>]) {
    session.step(name, packets, SETTLE);
    sort_values(session);
}

fn sort_values(session: &mut Session) {
    session
        .transcript
        .note(format!("{SORTED_VALUES}{}", value_prefixes().join(",")));
}

fn step_with_each_intersection_once(session: &mut Session, name: &str, packets: &[Vec<u8>]) {
    session.step_for(name, packets, SETTLE);
    sort_values(session);
    keep_intersections(session, true);
}

fn step_after_intersections(session: &mut Session, name: &str, packets: &[Vec<u8>]) {
    session.step(name, packets, SETTLE);
    keep_intersections(session, false);
}

fn keep_intersections(session: &mut Session, once: bool) {
    let block = play::debug_block_value([0; 3], subscription(BLOCK_INTERSECTIONS), None);
    let rule = format!(
        "{KEPT_INTERSECTIONS}{:02x},{:02x},{}",
        block[0],
        block[9],
        if once { "once" } else { "none" }
    );
    session.transcript.note(rule);
}

fn subscribes(session: &mut Session) {
    session.transcript.confirm_teleports = true;
    session.step("shortens view", &[short_view()], SETTLE);
    step_with_sorted_values(
        session,
        "subscribes to raids",
        &[play::debug_subscription_request(&[raids()])],
    );
    step_with_sorted_values(session, "moves to new chunks", &[play::chat_command(AWAY)]);
    session.step(
        "subscribes to nothing",
        &[play::debug_subscription_request(&[])],
        SETTLE,
    );
    step_with_sorted_values(
        session,
        "subscribes to raids again",
        &[play::debug_subscription_request(&[raids()])],
    );
    step_with_sorted_values(
        session,
        "subscribes to bee hives",
        &[play::debug_subscription_request(&[subscription(BEE_HIVES)])],
    );
    step_with_sorted_values(
        session,
        "places a hive",
        &[play::chat_command(PLACES_A_HIVE)],
    );
    step_with_sorted_values(
        session,
        "breaks the hive",
        &[play::chat_command(BREAKS_THE_HIVE)],
    );
    step_with_sorted_values(
        session,
        "places a bell",
        &[play::chat_command(PLACES_A_BELL)],
    );
    let pois = [subscription(POIS), subscription(VILLAGE_SECTIONS)];
    step_with_sorted_values(
        session,
        "subscribes to pois and village sections",
        &[play::debug_subscription_request(&pois)],
    );
    step_with_sorted_values(
        session,
        "breaks the bell",
        &[play::chat_command(BREAKS_THE_HIVE)],
    );
    step_with_sorted_values(
        session,
        "places the bell again",
        &[play::chat_command(PLACES_A_BELL)],
    );
    let events = [subscription(GAME_EVENTS), subscription(NEIGHBOR_UPDATES)];
    step_with_sorted_values(
        session,
        "subscribes to game events and neighbor updates",
        &[play::debug_subscription_request(&events)],
    );
    step_with_sorted_values(
        session,
        "places a catalyst and glass",
        &[
            play::chat_command(PLACES_A_CATALYST),
            play::chat_command(PLACES_GLASS),
        ],
    );
    step_with_sorted_values(
        session,
        "destroys the glass",
        &[play::chat_command(DESTROYS_THE_GLASS)],
    );
    step_with_sorted_values(
        session,
        "subscribes to game event listeners",
        &[play::debug_subscription_request(&[subscription(
            GAME_EVENT_LISTENERS,
        )])],
    );
    step_with_sorted_values(
        session,
        "places a sensor",
        &[play::chat_command(PLACES_A_SENSOR)],
    );
    step_with_sorted_values(
        session,
        "summons an allay",
        &[play::chat_command(SUMMONS_AN_ALLAY)],
    );
    step_with_sorted_values(
        session,
        "places a cobweb in the operator's head",
        &[play::chat_command(PLACES_A_COBWEB)],
    );
    step_with_each_intersection_once(
        session,
        "subscribes to block intersections",
        &[play::debug_subscription_request(&[subscription(
            BLOCK_INTERSECTIONS,
        )])],
    );
    step_after_intersections(
        session,
        "subscribes to tick times",
        &[play::debug_subscription_request(&[subscription(TICK_TIME)])],
    );
    session.step(
        "stops the tick times",
        &[play::debug_subscription_request(&[])],
        SETTLE,
    );
    session.step("hears no tick times", &[], SETTLE);
}

fn asks_in_vain(session: &mut Session) {
    session.step(
        "subscribes to raids without being an operator",
        &[play::debug_subscription_request(&[raids()])],
        SETTLE,
    );
    session.step(
        "subscribes to tick times without being an operator",
        &[play::debug_subscription_request(&[subscription(TICK_TIME)])],
        SETTLE,
    );
}
