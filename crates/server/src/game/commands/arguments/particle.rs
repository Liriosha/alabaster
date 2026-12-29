use calcite_brigadier::StringReader;
use calcite_data::registry;
use calcite_items::{Value, decode_particle};
use calcite_nbt::{Compound, Tag};

use super::super::message::{CommandError, failure, failure_at, string as string_tag};
use super::item_stack::CommandItems;
use super::read_identifier;

pub const PARTICLE_TYPES: &str = "minecraft:particle_type";
const OPTIONS_START: char = '{';

#[derive(Debug, Clone, PartialEq)]
pub struct ParticleInput {
    pub kind: u32,
    pub options: Value,
}

pub fn parse_particle(reader: &mut StringReader) -> Result<ParticleInput, CommandError> {
    let id = read_identifier(reader)?;
    let Some(kind) = registry(PARTICLE_TYPES).and_then(|types| types.id_of(&id)) else {
        return Err(failure_at(
            "particle.notFound",
            vec![string_tag(&id)],
            reader,
        ));
    };
    let options = if reader.peek() == Some(OPTIONS_START) {
        calcite_snbt::parse(reader)?
    } else {
        Tag::Compound(Compound::new())
    };
    let context = CommandItems::new();
    let decoded = decode_particle(&context, kind as u32, &options).into_result();
    if let Some(interrupted) = context.interrupted(reader) {
        return Err(interrupted);
    }
    let options = decoded
        .map_err(|message| failure("particle.invalidOptions", vec![string_tag(&message)]))?;
    Ok(ParticleInput {
        kind: kind as u32,
        options,
    })
}
