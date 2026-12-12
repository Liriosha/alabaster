use std::net::SocketAddr;
use std::time::Duration;

use calcite_data::registry;
use calcite_protocol::play;

use super::party::{Party, compare_parties};
use super::players::OPERATOR;

pub const GROOM: &str = "Groom";
const ENTITY_TYPES: &str = "minecraft:entity_type";
const PIG: &str = "minecraft:pig";
const HOME: &str = "tp @s 0.5 -60 0.5 0 0";
const BESIDE: &str = "tp Groom 0.5 -60 4.5 180 0";
const SADDLED: &str = r#"summon pig 2.5 -60 0.5 {NoAI:1b,Silent:1b,Rotation:[90f,0f],equipment:{saddle:{id:"minecraft:saddle"}}}"#;
const DROPLESS: &str = "gamerule mob_drops false";
const CLEARED: &str = "kill @e[type=pig]";
const DYING: Duration = Duration::from_millis(3500);

pub fn compare(vanilla: SocketAddr, ours: SocketAddr) -> Vec<String> {
    compare_parties((vanilla, None), (ours, None), "remounting", plot)
}

fn command(party: &mut Party<'_>, command: &str) {
    party.step(
        OPERATOR,
        &format!("/{command}"),
        &[play::chat_command(command)],
    );
}

fn joins(party: &mut Party<'_>) {
    party.join(OPERATOR);
    party.confirm_teleports(OPERATOR);
    party.mask_player_heads(OPERATOR);
}

fn plot(party: &mut Party<'_>) {
    joins(party);
    party.join(GROOM);
    party.mask_player_heads(GROOM);
    command(party, DROPLESS);
    command(party, HOME);
    command(party, BESIDE);
    command(party, SADDLED);
    let pig_type = registry(ENTITY_TYPES)
        .and_then(|types| types.id_of(PIG))
        .expect("vanilla has pigs") as i32;
    let pig = party
        .session(OPERATOR)
        .transcript
        .spawned
        .iter()
        .rev()
        .find(|(_, kind)| *kind == pig_type)
        .map(|(id, _)| *id)
        .expect("a pig was summoned");
    let mount = play::interact(&play::InteractRequest {
        entity: pig,
        hand: 0,
        location: [0.0, 0.5, 0.0],
        secondary: false,
    });
    party.step(OPERATOR, "mounts the pig", &[mount]);
    party.leave(OPERATOR);
    joins(party);
    party.step(OPERATOR, "sneaks off the pig", &[play::player_input(true)]);
    party.step(OPERATOR, "stands up", &[play::player_input(false)]);
    party.leave(OPERATOR);
    joins(party);
    party.step_for(
        OPERATOR,
        &format!("/{CLEARED}"),
        &[play::chat_command(CLEARED)],
        DYING,
    );
}
