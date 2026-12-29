use calcite_codec::{DataResult, Either, either};
use calcite_java::double_to_string;
use calcite_java::json::JsonElement;
use calcite_nbt::{Compound, Tag};

use crate::decode::{Decoding, decode};
use crate::encode::encode;
use crate::schema::{Custom, DOUBLE, INT, Schema, optional};
use crate::value::Value;

pub struct Bounds {
    number: &'static Schema,
    range: &'static Schema,
}

const DOUBLE_RANGE: Schema = Schema::Record(&[optional("min", &DOUBLE), optional("max", &DOUBLE)]);
const INT_RANGE: Schema = Schema::Record(&[optional("min", &INT), optional("max", &INT)]);

pub const DOUBLE_BOUNDS: Schema = Schema::Custom(&Bounds {
    number: &DOUBLE,
    range: &DOUBLE_RANGE,
});
pub const INT_BOUNDS: Schema = Schema::Custom(&Bounds {
    number: &INT,
    range: &INT_RANGE,
});

fn shown(value: Option<&Value>) -> String {
    match value {
        Some(Value::Double(number)) => format!("Optional[{}]", double_to_string(*number)),
        Some(Value::Int(number)) => format!("Optional[{number}]"),
        _ => "Optional.empty".to_owned(),
    }
}

fn swapped(min: Option<&Value>, max: Option<&Value>) -> bool {
    match (min, max) {
        (Some(Value::Double(min)), Some(Value::Double(max))) => min > max,
        (Some(Value::Int(min)), Some(Value::Int(max))) => min > max,
        _ => false,
    }
}

impl Custom for Bounds {
    fn decode<'a>(&self, decoding: &Decoding, input: &'a JsonElement) -> DataResult<'a, Value> {
        let ranged = decode(decoding, self.range, input);
        either(ranged, || decode(decoding, self.number, input)).flat_map(|found| {
            let bounds = match found {
                Either::Left(range) => range,
                Either::Right(point) => Value::Record(vec![Some(point.clone()), Some(point)]),
            };
            if swapped(bounds.field(0), bounds.field(1)) {
                let (min, max) = (shown(bounds.field(0)), shown(bounds.field(1)));
                return DataResult::error(move || {
                    format!("Swapped bounds in range: {min} is higher than {max}")
                });
            }
            DataResult::Success(bounds)
        })
    }

    fn encode(&self, value: &Value) -> Tag {
        match (value.field(0), value.field(1)) {
            (Some(min), Some(max)) if min == max => encode(self.number, min),
            (min, max) => {
                let mut compound = Compound::new();
                for (name, bound) in [("min", min), ("max", max)] {
                    if let Some(bound) = bound {
                        compound.insert(name.to_owned(), encode(self.number, bound));
                    }
                }
                Tag::Compound(compound)
            }
        }
    }
}
