use calcite_codec::{DataResult, Either, Fields, either, json};
use calcite_java::json::JsonElement;
use calcite_nbt::Tag;

use crate::decode::Decoding;
use crate::schema::Custom;
use crate::value::Value;

pub struct InclusiveRange {
    pub min: i32,
    pub max: i32,
}

fn pair(input: &JsonElement) -> DataResult<'_, (i32, i32)> {
    let array = || {
        json::list(input, json::int).flat_map(|items| match items.len() {
            2 => DataResult::Success((items[0], items[1])),
            size if size > 2 => DataResult::Error(
                calcite_codec::Message::new(|| "Input is not a list of 2 elements".to_owned()),
                Some((items[0], items[1])),
            ),
            _ => DataResult::fixed("Input is not a list of 2 elements"),
        })
    };
    let object = || {
        json::map(input).flat_map(|members| {
            let mut fields = Fields::new();
            let min = fields.take(json::field(members, "min_inclusive", json::int));
            let max = fields.take(json::field(members, "max_inclusive", json::int));
            fields.finish(|| Some((min?, max?)))
        })
    };
    either(array(), object).map(Either::unwrap)
}

fn ordered<'a>((min, max): (i32, i32)) -> DataResult<'a, (i32, i32)> {
    if min <= max {
        DataResult::Success((min, max))
    } else {
        DataResult::fixed("min_inclusive must be less than or equal to max_inclusive")
    }
}

impl Custom for InclusiveRange {
    fn decode<'a>(&self, _: &Decoding, input: &'a JsonElement) -> DataResult<'a, Value> {
        let (low, high) = (self.min, self.max);
        let single = json::int(input).map(|value| (value, value));
        either(single, || pair(input))
            .map(Either::unwrap)
            .flat_map(ordered)
            .flat_map(move |(min, max)| {
                if min < low {
                    return DataResult::error(move || {
                        format!("Range limit too low, expected at least {low} [{min}-{max}]")
                    });
                }
                if max > high {
                    return DataResult::error(move || {
                        format!("Range limit too high, expected at most {high} [{min}-{max}]")
                    });
                }
                DataResult::Success(Value::List(vec![Value::Int(min), Value::Int(max)]))
            })
    }

    fn encode(&self, value: &Value) -> Tag {
        let (min, max) = (value.items()[0].int(), value.items()[1].int());
        if min == max {
            Tag::Int(min)
        } else {
            Tag::List(vec![Tag::Int(min), Tag::Int(max)])
        }
    }
}
