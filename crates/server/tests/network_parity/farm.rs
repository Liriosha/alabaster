use std::time::Duration;

use calcite_data::registry;
use calcite_protocol::play;

use super::combat::MEDIC;
use super::party::Party;
use super::players::OPERATOR;

const ENTITY_TYPES: &str = "minecraft:entity_type";
const FROZEN: &[&str] = &["tick freeze"];
const SETTLE: Duration = Duration::from_millis(1500);

pub fn entity_kind(name: &str) -> i32 {
    registry(ENTITY_TYPES)
        .and_then(|types| types.id_of(name))
        .unwrap_or_else(|| panic!("vanilla has {name}")) as i32
}

pub fn alone(party: &mut Party<'_>) {
    party.join(OPERATOR);
    party.scatter_drops();
}

pub fn gather(party: &mut Party<'_>) {
    party.join(OPERATOR);
    party.join(MEDIC);
    party.mask_player_heads(MEDIC);
    party.scatter_drops();
}

pub fn freeze(party: &mut Party<'_>) {
    commands(party, FROZEN, SETTLE);
}

pub fn commands(party: &mut Party<'_>, commands: &[&str], wait: Duration) -> Vec<i32> {
    let mut spawned = Vec::new();
    for command in commands {
        party.step_for(
            OPERATOR,
            &format!("/{command}"),
            &[play::chat_command(command)],
            wait,
        );
        if let Some(name) = command
            .strip_prefix("summon ")
            .and_then(|rest| rest.split(' ').next())
        {
            let kind = entity_kind(&format!("minecraft:{name}"));
            let latest = party
                .session(OPERATOR)
                .transcript
                .spawned
                .iter()
                .rev()
                .find(|(_, spawned)| *spawned == kind);
            spawned.extend(latest.map(|(id, _)| *id));
        }
    }
    spawned
}
