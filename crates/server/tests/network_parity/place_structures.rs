use std::net::SocketAddr;
use std::time::Duration;

use calcite_data::entity_data_ids::{CAT_DATA_SOUND_VARIANT_ID, CAT_DATA_VARIANT_ID};

use super::commands::{run, suggest};
use super::join::Session;
use super::players::OPERATOR;
use super::scenario::compare_scenarios;
use super::spawned::type_id;

pub const GROUP: &str = "place-structures";
const LIGHT_SETTLES: Duration = Duration::from_secs(2);

const PLACES: &[&str] = &[
    "gamerule random_tick_speed 0",
    "tick freeze",
    "place structure minecraft:nope",
    "place structure minecraft:nether_fossil 5000 -60 5000",
    "place structure minecraft:nether_fossil -40 -60 8",
    "place structure minecraft:nether_fossil 40 -60 -40",
    "place structure minecraft:trail_ruins 24 -60 24",
    "execute positioned -40 -60 -60 run place structure minecraft:nether_fossil",
    "place jigsaw minecraft:nope minecraft:road_anchor 2",
    "place jigsaw minecraft:trail_ruins/tower minecraft:road_anchor 2 5000 -60 5000",
    "place jigsaw minecraft:trail_ruins/tower minecraft:nope 3 -24 -60 -24",
    "place jigsaw minecraft:trail_ruins/tower minecraft:tower_bottom_1 2 -24 -60 -24",
    "place jigsaw minecraft:trail_ruins/tower minecraft:road_anchor 3 -60 -60 40",
    "place jigsaw minecraft:trail_ruins/roads minecraft:road_in 4 40 -60 40",
    "place jigsaw minecraft:trial_chambers/spawner/melee minecraft:spawner_connector 2 20 -60 60",
    "execute positioned 10 -60 -10 run place jigsaw minecraft:trail_ruins/tower minecraft:road_anchor 1",
];
const HUT: &[&str] = &["place structure minecraft:swamp_hut 60 -60 -60"];
const HUT_MOBS: &[&str] = &[
    "execute if entity @e[type=minecraft:witch]",
    "execute if entity @e[type=minecraft:cat]",
    "data get entity @e[type=minecraft:witch,limit=1] PersistenceRequired",
    "data get entity @e[type=minecraft:cat,limit=1] PersistenceRequired",
    "gamerule mob_drops false",
    "kill @e[type=minecraft:witch]",
    "kill @e[type=minecraft:cat]",
];
const WITCH: &str = "minecraft:witch";
const CAT: &str = "minecraft:cat";
const THAW: &[&str] = &["tick unfreeze"];
const SUGGESTIONS: &[&str] = &[
    "/place structure minecraft:t",
    "/place jigsaw ",
    "/place jigsaw minecraft:trail_ruins/",
    "/place jigsaw minecraft:trail_ruins/tower minecraft:",
];

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_scenarios((vanilla, None), (ours, None), GROUP, &[(OPERATOR, place)])
}

fn place(session: &mut Session) {
    run(session, PLACES);
    session.transcript.attributes_last = true;
    session
        .transcript
        .hidden_mover_kinds
        .extend([type_id(WITCH), type_id(CAT)]);
    session.transcript.dropped_data = vec![CAT_DATA_VARIANT_ID, CAT_DATA_SOUND_VARIANT_ID];
    run(session, HUT);
    run(session, HUT_MOBS);
    session.transcript.dropped_data = Vec::new();
    run(session, THAW);
    suggest(session, SUGGESTIONS);
    session.step("lets the light settle", &[], LIGHT_SETTLES);
}
