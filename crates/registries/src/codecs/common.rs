use calcite_codec::{DataResult, json};
use calcite_java::json::JsonElement;
use calcite_nbt::{Compound, Tag};

use crate::decode::Decoding;
use crate::schema::{Custom, FLOAT, Field, Preset, Schema, holder, lenient_optional, required};
use crate::text::converted;
use crate::value::Value;

pub const SOUND_EVENT_DIRECT: Schema = Schema::Record(&[
    required("sound_id", &Schema::Identifier),
    lenient_optional("range", &FLOAT),
]);
pub const SOUND_EVENT: Schema = holder("minecraft:sound_event", &SOUND_EVENT_DIRECT);
pub const ASSET_ID: Field = required("asset_id", &Schema::Identifier);

pub struct Style;

impl Custom for Style {
    fn decode<'a>(&self, _: &Decoding, input: &'a JsonElement) -> DataResult<'a, Value> {
        json::map(input).map(|_| Value::Nbt(converted(input)))
    }

    fn encode(&self, value: &Value) -> Tag {
        value.nbt().clone()
    }
}

pub const STYLE: Schema = Schema::Custom(&Style);
pub const EMPTY_STYLE: Preset = Preset::Built(|| Value::Nbt(Tag::Compound(Compound::new())));
