use calcite_codec::DataResult;
use calcite_items::{Stored, decode_typed_particle, encode_typed_particle};
use calcite_java::json::JsonElement;
use calcite_nbt::Tag;

use crate::decode::Decoding;
use crate::schema::{Custom, Schema};
use crate::text::converted;
use crate::value::Value;

pub struct Particle;

pub const PARTICLE: Schema = Schema::Custom(&Particle);

impl Custom for Particle {
    fn decode<'a>(&self, _: &Decoding, input: &'a JsonElement) -> DataResult<'a, Value> {
        let tag = converted(input);
        decode_typed_particle(&Stored, &tag)
            .detach()
            .map(|(particle, options)| Value::Nbt(encode_typed_particle(particle, &options)))
    }

    fn encode(&self, value: &Value) -> Tag {
        value.nbt().clone()
    }
}
