use calcite_data::registry;

use super::join::Session;

const ENTITY_TYPES: &str = "minecraft:entity_type";

pub fn type_id(name: &str) -> i32 {
    registry(ENTITY_TYPES)
        .and_then(|types| types.id_of(name))
        .expect("vanilla has the type") as i32
}

pub fn last_spawned(session: &Session, name: &str) -> i32 {
    let kind = type_id(name);
    session
        .transcript
        .spawned
        .iter()
        .rev()
        .find(|(_, spawned)| *spawned == kind)
        .map(|(id, _)| *id)
        .expect("the entity was spawned")
}
