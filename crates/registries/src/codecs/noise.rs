use calcite_codec::{DataResult, json};
use calcite_java::json::JsonElement;
use calcite_nbt::Tag;

use crate::decode::{Decoding, decode};
use crate::encode::encode;
use crate::schema::{
    Custom, ListShape, Preset, Schema, codec_double_range, codec_int_range, defaulted, required,
};
use crate::value::Value;

pub struct Legacy;

impl Custom for Legacy {
    fn decode<'a>(&self, _: &Decoding, input: &'a JsonElement) -> DataResult<'a, Value> {
        json::string(input).flat_map(|text| match text {
            "legacy" => DataResult::Success(Value::String(text.to_owned())),
            other => DataResult::error(move || format!("Invalid normalization type: {other}")),
        })
    }

    fn encode(&self, value: &Value) -> Tag {
        Tag::String(value.text().to_owned())
    }
}

const BASE_AMPLITUDE: Schema = codec_double_range(1.0E-5_f32 as f64, 1_000_000.0);
const BASE_OCTAVE: Schema = codec_int_range(-32, 32);
const OCTAVE_COUNT: Schema = codec_int_range(1, 32);
const NORMALIZATION: Schema = Schema::Either(&Schema::Bool, &Schema::Custom(&Legacy));
const AMPLITUDE: Schema = codec_double_range(0.0, 1_000_000.0);
const AMPLITUDE_MODIFIERS: Schema = Schema::List(ListShape {
    element: &AMPLITUDE,
    min: 0,
    max: 32,
});
const ENABLED: Preset = Preset::Built(|| Value::First(Box::new(Value::Bool(true))));

pub const NOISE_FIELDS: Schema = Schema::Record(&[
    defaulted("base_amplitude", &BASE_AMPLITUDE, Preset::Double(1.0)),
    required("base_octave", &BASE_OCTAVE),
    defaulted("octave_count", &OCTAVE_COUNT, Preset::Int(1)),
    defaulted("normalize", &NORMALIZATION, ENABLED),
    defaulted(
        "amplitude_modifiers",
        &AMPLITUDE_MODIFIERS,
        Preset::EmptyList,
    ),
]);

pub struct NoiseParameters;

pub const NOISE_PARAMETERS: Schema = Schema::Custom(&NoiseParameters);
pub const NOISE: Schema = crate::schema::holder("minecraft:worldgen/noise", &NOISE_PARAMETERS);

impl Custom for NoiseParameters {
    fn decode<'a>(&self, decoding: &Decoding, input: &'a JsonElement) -> DataResult<'a, Value> {
        decode(decoding, &NOISE_FIELDS, input).flat_map(|value| {
            let modifiers = value.at(4).items().len();
            let octaves = value.at(2).int();
            if modifiers != 0 && modifiers != octaves as usize {
                return DataResult::error(move || {
                    format!(
                        "amplitude_modifiers had size {modifiers}, but octave_count was {octaves}"
                    )
                });
            }
            DataResult::Success(value)
        })
    }

    fn encode(&self, value: &Value) -> Tag {
        encode(&NOISE_FIELDS, value)
    }
}
