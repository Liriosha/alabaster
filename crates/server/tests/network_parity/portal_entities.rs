use std::net::SocketAddr;
use std::time::Duration;

use calcite_data::packets::play::clientbound as play_out;
use calcite_data::registry;
use calcite_protocol::play::{self, InteractRequest, MovePlayer, MoveVehicle};

use super::combat::command;
use super::igniting::STOKER;
use super::normalize::hex;
use super::party::{Party, compare_parties};
use super::players::OPERATOR;
use super::sight::WATCHER;

pub const GROUP: &str = "portal-entities";
pub const SETUP: &[&str] = &[
    "gamerule random_tick_speed 0",
    "gamerule fire_spread_radius_around_player 0",
    "gamerule locator_bar false",
    "gamerule mob_drops false",
];

const AWAY: &str = "tp @s -96.5 -60 0.5";
const KNOWN_BIOME: &str =
    "advancement grant Watcher only minecraft:nether/explore_nether minecraft:nether_wastes";
const WATCH: [&str; 2] = [
    "gamemode spectator Watcher",
    "execute in minecraft:the_nether run tp Watcher 12.5 36 4.5 90 30",
];
const PORTAL: [&str; 3] = [
    "fill -4 -60 -1 -4 -55 3 obsidian",
    "fill -4 -59 0 -4 -56 2 air",
    "fill -4 -59 0 -4 -56 2 nether_portal[axis=z]",
];
const ITEM: &str = r#"summon item -3.5 -59 1.5 {Item:{id:"minecraft:stick"},PickupDelay:32767s,Rotation:[135f,0f],UUID:[I;9,10,11,12]}"#;
const THROWN: &str = r#"summon item -3.5 -57.5 0.6 {Item:{id:"minecraft:stone"},PickupDelay:32767s,Motion:[0.0d,0.1d,0.25d],UUID:[I;13,14,15,16]}"#;
const ARROW: &str = "summon arrow -6.5 -57.5 1.5 {Motion:[1.0d,0.0d,0.0d],NoGravity:1b,pickup:0b,UUID:[I;25,26,27,28]}";
const ARROW_GONE: &str = "execute in minecraft:the_nether run kill @e[type=arrow]";
const SNOWBALL: &str =
    "summon snowball -6.5 -57.5 1.5 {Motion:[1.0d,0.0d,0.0d],NoGravity:1b,UUID:[I;29,30,31,32]}";
const SNOWBALL_GONE: &str = "execute in minecraft:the_nether run kill @e[type=snowball]";
const PIG: &str = "summon pig -3.5 -59 1.5 {NoAI:1b,Silent:1b,UUID:[I;1,2,3,4]}";
const FAR_OWNED_MIST: &str = r#"summon lingering_potion -90.5 -57 0.5 {UUID:[I;33,34,35,36],Owner:[I;1,2,3,4],Item:{id:"minecraft:lingering_potion",components:{"minecraft:potion_contents":{potion:"minecraft:long_swiftness"}}},Motion:[0.0d,-0.5d,0.0d]}"#;
const MIST_OWNER: [&str; 2] = [
    "data get entity @e[type=area_effect_cloud,limit=1] Owner",
    "kill @e[type=area_effect_cloud]",
];
const GONE: [&str; 2] = [
    "execute in minecraft:the_nether run kill @e[type=item]",
    "execute in minecraft:the_nether run kill @e[type=pig]",
];
const GATEWAY: &str = "setblock 6 -60 -13 end_gateway{exit_portal:[I;6,-60,-20]}";
const GATEWAY_ITEM: &str = r#"summon item 6.5 -60 -12.5 {Item:{id:"minecraft:stone"},PickupDelay:32767s,NoGravity:1b,UUID:[I;17,18,19,20]}"#;
const GATEWAY_GONE: [&str; 2] = ["setblock 6 -60 -13 air", "kill @e[type=item]"];
const ARRIVAL: Duration = Duration::from_secs(3);
const RIDE_PORTAL: [&str; 3] = [
    "fill 4 -61 -1 4 -56 3 obsidian",
    "fill 4 -60 0 4 -57 2 air",
    "fill 4 -60 0 4 -57 2 nether_portal[axis=z]",
];
const STEERING: [&str; 2] = [
    "give Stoker minecraft:carrot_on_a_stick",
    r#"summon pig 2.5 -60 1.5 {NoAI:1b,Silent:1b,Rotation:[270f,0f],UUID:[I;21,22,23,24],equipment:{saddle:{id:"minecraft:saddle"}}}"#,
];
const LANDING: [&str; 4] = [
    "tick freeze",
    r#"summon item 4.5 -59.7 1.5 {Item:{id:"minecraft:stick"},PickupDelay:32767s,Motion:[0.0d,-0.1d,0.0d],UUID:[I;37,38,39,40]}"#,
    "setblock 7 -60 1 minecraft:sculk_sensor",
    "tick step 12",
];
const LANDED: [&str; 5] = [
    "execute if block 7 -60 1 minecraft:sculk_sensor[sculk_sensor_phase=active]",
    "setblock 7 -60 1 minecraft:air",
    "execute in minecraft:the_nether run data get entity @e[type=item,limit=1] Motion",
    "execute in minecraft:the_nether run kill @e[type=item]",
    "tick unfreeze",
];
const BESIDE_RIDE_PORTAL: [f64; 3] = [3.0, -60.0, 1.5];
const IN_RIDE_PORTAL: [f64; 3] = [4.5, -60.0, 1.5];
const OUT_OF_PORTAL: MovePlayer = MovePlayer {
    position: Some(BESIDE_RIDE_PORTAL),
    rotation: None,
    on_ground: false,
    horizontal_collision: false,
};
const RIDDEN_GONE: &str = "execute in minecraft:the_nether run kill @e[type=pig]";
const CARROT_SLOT: i16 = 3;
const ENTITY_TYPES: &str = "minecraft:entity_type";
const PIG_TYPE: &str = "minecraft:pig";
const STANDING_POSE: &str = "6=0";

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), GROUP, play)
}

fn play(party: &mut Party<'_>) {
    party.join(OPERATOR);
    party.confirm_teleports(OPERATOR);
    command(party, OPERATOR, &[AWAY]);
    party.join(STOKER);
    party.confirm_teleports(STOKER);
    party.join(WATCHER);
    party.confirm_teleports(WATCHER);
    command(party, OPERATOR, &[KNOWN_BIOME]);
    for line in WATCH {
        command(party, OPERATOR, &[line]);
    }
    party.step_for(WATCHER, "arrives in the Nether", &[], ARRIVAL);
    for line in PORTAL {
        command(party, OPERATOR, &[line]);
    }
    command(party, OPERATOR, &[ITEM]);
    party.step_for(
        STOKER,
        "watches a stick go through the portal",
        &[],
        ARRIVAL,
    );
    command(party, OPERATOR, &[THROWN]);
    party.step_for(
        STOKER,
        "watches a stone fly through the portal",
        &[],
        ARRIVAL,
    );
    command(party, OPERATOR, &[ARROW]);
    party.step_for(
        STOKER,
        "watches an arrow fly through the portal",
        &[],
        ARRIVAL,
    );
    command(party, OPERATOR, &[ARROW_GONE]);
    command(party, OPERATOR, &[SNOWBALL]);
    party.step_for(
        STOKER,
        "watches a snowball fly through the portal",
        &[],
        ARRIVAL,
    );
    command(party, OPERATOR, &[SNOWBALL_GONE]);
    command(party, OPERATOR, &[PIG]);
    party.step_for(STOKER, "watches a pig go through the portal", &[], ARRIVAL);
    command(party, OPERATOR, &[FAR_OWNED_MIST]);
    party.step_for(
        OPERATOR,
        "watches a mist owned by the pig in the Nether",
        &[],
        ARRIVAL,
    );
    for line in MIST_OWNER {
        command(party, OPERATOR, &[line]);
    }
    for line in GONE {
        command(party, OPERATOR, &[line]);
    }
    party.step_for(WATCHER, "watches them die", &[], ARRIVAL);
    command(party, OPERATOR, &[GATEWAY]);
    command(party, OPERATOR, &[GATEWAY_ITEM]);
    party.step_for(STOKER, "watches a stone go through a gateway", &[], ARRIVAL);
    for line in GATEWAY_GONE {
        command(party, OPERATOR, &[line]);
    }
    ride_through(party);
    for line in LANDING {
        command(party, OPERATOR, &[line]);
    }
    party.step_for(
        STOKER,
        "watches a stick land as it leaves through the portal",
        &[],
        ARRIVAL,
    );
    for line in LANDED {
        command(party, OPERATOR, &[line]);
    }
    party.leave(WATCHER);
    party.leave(STOKER);
    party.leave(OPERATOR);
}

fn ride_through(party: &mut Party<'_>) {
    for line in RIDE_PORTAL.iter().chain(&STEERING) {
        command(party, OPERATOR, &[line]);
    }
    let pig = registry(ENTITY_TYPES)
        .and_then(|types| types.id_of(PIG_TYPE))
        .expect("vanilla has pigs") as i32;
    let ridden = party
        .session(STOKER)
        .transcript
        .spawned
        .iter()
        .rev()
        .find(|(_, kind)| *kind == pig)
        .map(|(id, _)| *id)
        .expect("the pig was summoned");
    let mount = play::interact(&InteractRequest {
        entity: ridden,
        hand: 0,
        location: [0.0, 0.5, 0.0],
        secondary: false,
    });
    party.step(STOKER, "mounts the saddled pig", &[mount]);
    party.step(
        STOKER,
        "drives the pig without holding the stick",
        &[drive(BESIDE_RIDE_PORTAL)],
    );
    party.step(
        STOKER,
        "holds the carrot on a stick",
        &[play::set_carried_item(CARROT_SLOT)],
    );
    party.step(
        STOKER,
        "drives the pig up to the portal",
        &[drive(BESIDE_RIDE_PORTAL)],
    );
    party.step_for(
        STOKER,
        "rides the pig through the portal",
        &[drive(IN_RIDE_PORTAL)],
        ARRIVAL,
    );
    party.step_awaiting(
        STOKER,
        "sneaks off the pig",
        &[play::player_input(true)],
        respawned,
    );
    party.step_awaiting(STOKER, "stands up", &[play::player_input(false)], stood_up);
    party.step(
        STOKER,
        "steps out of the portal",
        &[play::move_player(&OUT_OF_PORTAL), play::client_tick_end()],
    );
    command(party, OPERATOR, &[RIDDEN_GONE]);
}

fn drive(position: [f64; 3]) -> Vec<u8> {
    play::move_vehicle(&MoveVehicle {
        position,
        rotation: [270.0, 0.0],
        on_ground: true,
    })
}

fn respawned(entry: &str) -> bool {
    entry.starts_with(&hex(&[play_out::RESPAWN as u8]))
}

fn stood_up(entry: &str) -> bool {
    entry
        .strip_prefix(&format!("{:02x} entity ", play_out::SET_ENTITY_DATA))
        .is_some_and(|data| data.split(' ').any(|value| value == STANDING_POSE))
}
