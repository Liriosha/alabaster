use calcite_codec::{DataResult, Either, Fields, Message, either, json};
use calcite_java::float_to_string;
use calcite_java::json::JsonElement;
use calcite_nbt::Tag;

use crate::decode::{Decoding, decode};
use crate::schema::{Custom, Schema, codec_float_range, required};
use crate::value::Value;

const POINT: Schema = codec_float_range(-2.0, 2.0);
pub const CLIMATE_PARAMETER: Schema = Schema::Custom(&ClimateParameter);
pub const PARAMETER_POINT: Schema = Schema::Record(&[
    required("temperature", &CLIMATE_PARAMETER),
    required("humidity", &CLIMATE_PARAMETER),
    required("continentalness", &CLIMATE_PARAMETER),
    required("erosion", &CLIMATE_PARAMETER),
    required("depth", &CLIMATE_PARAMETER),
    required("weirdness", &CLIMATE_PARAMETER),
    required("offset", &codec_float_range(0.0, 1.0)),
]);

pub struct ClimateParameter;

fn point<'a>(decoding: &Decoding, input: &'a JsonElement) -> DataResult<'a, f32> {
    decode(decoding, &POINT, input).map(|value| value.float())
}

fn interval<'a>(min: f32, max: f32) -> DataResult<'a, (f32, f32)> {
    if min.total_cmp(&max).is_gt() {
        return DataResult::error(move || {
            format!(
                "Cannon construct interval, min > max ({} > {})",
                float_to_string(min),
                float_to_string(max)
            )
        });
    }
    DataResult::Success((min, max))
}

fn array<'a>(decoding: &Decoding, input: &'a JsonElement) -> DataResult<'a, (f32, f32)> {
    json::list(input, |item| point(decoding, item)).flat_map(|items| match items.len() {
        2 => interval(items[0], items[1]),
        size if size > 2 => DataResult::Error(
            Message::new(|| "Input is not a list of 2 elements".to_owned()),
            Some((items[0], items[1])),
        )
        .flat_map(|(min, max)| interval(min, max)),
        _ => DataResult::fixed("Input is not a list of 2 elements"),
    })
}

fn object<'a>(decoding: &Decoding, input: &'a JsonElement) -> DataResult<'a, (f32, f32)> {
    json::map(input)
        .flat_map(|members| {
            let mut fields = Fields::new();
            let min = fields.take(json::field(members, "min", |value| point(decoding, value)));
            let max = fields.take(json::field(members, "max", |value| point(decoding, value)));
            fields.finish(|| Some((min?, max?)))
        })
        .flat_map(|(min, max)| interval(min, max))
}

impl Custom for ClimateParameter {
    fn decode<'a>(&self, decoding: &Decoding, input: &'a JsonElement) -> DataResult<'a, Value> {
        let single = point(decoding, input).flat_map(|value| interval(value, value));
        let ranged =
            || either(array(decoding, input), || object(decoding, input)).map(Either::unwrap);
        either(single, ranged)
            .map(Either::unwrap)
            .map(|(min, max)| Value::List(vec![Value::Float(min), Value::Float(max)]))
    }

    fn encode(&self, value: &Value) -> Tag {
        let (min, max) = (value.items()[0].float(), value.items()[1].float());
        if min == max {
            Tag::Float(min)
        } else {
            Tag::List(vec![Tag::Float(min), Tag::Float(max)])
        }
    }
}
