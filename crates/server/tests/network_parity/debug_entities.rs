use std::net::SocketAddr;
use std::time::Duration;

use calcite_data::entity_data_ids::MOB_DATA_MOB_FLAGS_ID;
use calcite_protocol::play;

use super::commands::{self, step_ticks_at_once};
use super::debug_values::{step_with_sorted_values, subscription};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;
use super::spawned::type_id;

pub const GROUP: &str = "debug-entities";
const SETTLE: Duration = Duration::from_millis(1500);
const GOAL_SELECTORS: &str = "minecraft:goal_selectors";
const BEES: &str = "minecraft:bees";
const BREEZES: &str = "minecraft:breezes";
const BRAINS: &str = "minecraft:brains";
const SUMMONS_EVERY_MOB: &str = "function debug:mobs";
const FREEZES: &str = "tick freeze";
const ENTITY_PATHS: &str = "minecraft:entity_paths";
const HUSK: &str = "minecraft:husk";
const HUNTING_FIELD: &[&str] = &[
    "difficulty normal",
    "gamemode survival",
    "execute at @s align xz run fill ~2 ~ ~-1 ~2 ~1 ~1 minecraft:stone",
];
const HUNTER: &str = r#"execute at @s align xz run summon husk ~4.5 ~ ~0.5 {UUID:[I;7,7,16,1],OnGround:1b,Silent:1b,PersistenceRequired:1b,Rotation:[90f,0f],last_hurt_by_mob:[I;-982590778,288635462,-1486187044,-1744291595],ticks_since_last_hurt_by_mob:1,attributes:[{id:"minecraft:movement_speed",base:0.0d}]}"#;
const HUNT_TICKS: u64 = 4;

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios((vanilla, None), (ours, None), GROUP, &[(OPERATOR, watches)])
}

fn hunts(session: &mut Session) {
    session.transcript.mask_mob_heads = true;
    session
        .transcript
        .hidden_mover_kinds
        .extend([type_id(HUSK)]);
    session.transcript.dropped_data = vec![MOB_DATA_MOB_FLAGS_ID];
    commands::run(session, HUNTING_FIELD);
    step_with_sorted_values(
        session,
        "subscribes to entity paths",
        &[play::debug_subscription_request(&[subscription(
            ENTITY_PATHS,
        )])],
    );
    session.step(
        "summons a husk that hunts the player",
        &[play::chat_command(HUNTER)],
        SETTLE,
    );
    step_ticks_at_once(session, HUNT_TICKS);
}

fn watches(session: &mut Session) {
    session.step("freezes the game", &[play::chat_command(FREEZES)], SETTLE);
    hunts(session);
    session.step(
        "summons every mob",
        &[play::chat_command(SUMMONS_EVERY_MOB)],
        SETTLE,
    );
    step_with_sorted_values(
        session,
        "subscribes to goal selectors",
        &[play::debug_subscription_request(&[subscription(
            GOAL_SELECTORS,
        )])],
    );
    step_with_sorted_values(
        session,
        "subscribes to bees",
        &[play::debug_subscription_request(&[subscription(BEES)])],
    );
    step_with_sorted_values(
        session,
        "subscribes to breezes",
        &[play::debug_subscription_request(&[subscription(BREEZES)])],
    );
    step_with_sorted_values(
        session,
        "subscribes to brains",
        &[play::debug_subscription_request(&[subscription(BRAINS)])],
    );
}
