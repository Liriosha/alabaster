use std::collections::HashSet;
use std::net::SocketAddr;
use std::time::Duration;

use calcite_protocol::play::MovePlayer;
use calcite_protocol::{Reader, play};

use super::combat::{command, creep, sprint};
use super::drops::{Drops, is_item, is_player, masked_add_entity};
use super::normalize::hex;
use super::party::{Party, compare_parties};
use super::players::OPERATOR;
use super::sight::short_view;

pub const PHOENIX: &str = "Phoenix";
pub const HOARDER: &str = "Hoarder";
const PERFORM_RESPAWN: i32 = 0;
const REMOVAL_QUIET: Duration = Duration::from_millis(1500);
const OPERATOR_STOPS: [[f64; 2]; 2] = [[-8.5, 0.5], [-17.5, 0.5]];
const PHOENIX_STOPS: [[f64; 2]; 1] = [[7.5, 0.5]];
const FORCED_POINT: [f64; 3] = [4.5, -60.0, 6.5];
const SUPPORT_RESEND_TICKS: u32 = 200;
const UUID_BYTES: usize = 16;
const HEAD_FROM_END: usize = 2;

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties(
        (vanilla, None),
        (ours, None),
        "combat-respawn",
        die_and_return,
    )
}

pub fn compare_drops(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties(
        (vanilla, None),
        (ours, None),
        "combat-drops",
        die_and_scatter,
    )
}

fn die_and_scatter(party: &mut Party<'_>) {
    party.join(OPERATOR);
    party.scatter_drops_for(OPERATOR);
    party.step(OPERATOR, "shortens view", &[short_view()]);
    command(
        party,
        OPERATOR,
        &["gamerule natural_health_regeneration false"],
    );
    creep(party, OPERATOR, &OPERATOR_STOPS);
    party.join(HOARDER);
    party.scatter_drops_for(HOARDER);
    party.step(HOARDER, "shortens view", &[short_view()]);
    creep(party, HOARDER, &PHOENIX_STOPS);
    die_among_orbs(party);
    command(party, OPERATOR, &["data get entity Hoarder Inventory"]);
    party.leave(HOARDER);
}

fn respawn(party: &mut Party<'_>, label: &str) {
    party.step(PHOENIX, label, &[play::client_command(PERFORM_RESPAWN)]);
}

fn land(party: &mut Party<'_>, [x, y, z]: [f64; 3]) {
    let movement = MovePlayer {
        position: Some([x, y, z]),
        rotation: None,
        on_ground: true,
        horizontal_collision: false,
    };
    party.step(
        PHOENIX,
        "lands",
        &[play::move_player(&movement), play::client_tick_end()],
    );
}

fn die_and_wait(party: &mut Party<'_>, victim: &str) {
    let kill = format!("kill {victim}");
    party.step_for(
        OPERATOR,
        &format!("/{kill}"),
        &[play::chat_command(&kill)],
        REMOVAL_QUIET,
    );
}

fn die_among_orbs(party: &mut Party<'_>) {
    let bury = "function drops:bury";
    party.step_for(
        OPERATOR,
        &format!("/{bury}"),
        &[play::chat_command(bury)],
        REMOVAL_QUIET,
    );
}

fn die_and_return(party: &mut Party<'_>) {
    party.join(OPERATOR);
    party.mask_player_heads(OPERATOR);
    party.step(OPERATOR, "shortens view", &[short_view()]);
    command(
        party,
        OPERATOR,
        &["gamerule natural_health_regeneration false"],
    );
    creep(party, OPERATOR, &OPERATOR_STOPS);
    party.join(PHOENIX);
    party.step(PHOENIX, "shortens view", &[short_view()]);
    creep(party, PHOENIX, &PHOENIX_STOPS);
    sprint(party, SUPPORT_RESEND_TICKS);
    respawn(party, "asks to respawn alive");
    die_and_wait(party, PHOENIX);
    respawn(party, "respawns at the world spawn");
    respawn(party, "asks to respawn again");
    command(party, OPERATOR, &["gamerule keep_inventory true"]);
    command(party, OPERATOR, &["xp add Phoenix 3 levels"]);
    command(party, OPERATOR, &["give Phoenix minecraft:stone 5"]);
    command(party, OPERATOR, &["spawnpoint Phoenix 4 -60 6 90 0"]);
    command(party, OPERATOR, &["tick rate 5"]);
    command(party, OPERATOR, &["kill Phoenix"]);
    respawn(party, "respawns before its body is removed");
    land(party, FORCED_POINT);
    command(party, OPERATOR, &["tick rate 20"]);
    die_and_wait(party, PHOENIX);
    command(party, OPERATOR, &["setblock 4 -59 6 minecraft:glass"]);
    respawn(party, "respawns without its spawn block");
    command(
        party,
        OPERATOR,
        &["setblock 4 -60 -6 minecraft:red_bed[facing=east,part=foot]"],
    );
    command(party, OPERATOR, &["spawnpoint Phoenix 4 -60 -6"]);
    die_and_wait(party, PHOENIX);
    respawn(party, "respawns beside a bed");
    party.leave(PHOENIX);
}

pub fn masked_head(
    packet: &[u8],
    mut reader: Reader,
    tracked: (&mut HashSet<i32>, &mut HashSet<i32>),
    drops: Drops,
    (every, yaw): (bool, bool),
) -> String {
    let fields = reader.rest();
    let mut probe = Reader::new(fields);
    probe.varint().expect("entity id");
    let mut skip = Reader::new(fields);
    skip.varint().expect("entity id");
    let uuid_at = packet.len() - skip.rest().len();
    probe.bytes(UUID_BYTES).expect("entity uuid");
    let kind = probe.varint().expect("entity type");
    if !is_player(kind) && !(every && !is_item(kind)) {
        return masked_add_entity(packet, Reader::new(fields), tracked, drops);
    }
    let mut masked = packet.to_vec();
    let head = masked.len() - HEAD_FROM_END;
    masked[head] = 0;
    if yaw && !is_player(kind) {
        masked[head - 1] = 0;
    }
    if !is_player(kind) {
        masked[uuid_at..uuid_at + UUID_BYTES].fill(0);
    }
    format!("{} head masked", hex(&masked))
}
