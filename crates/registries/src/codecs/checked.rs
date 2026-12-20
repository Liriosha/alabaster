use calcite_codec::DataResult;
use calcite_codec::json::{self, Members};
use calcite_java::json::JsonElement;
use calcite_nbt::Tag;

use crate::decode::{Decoding, record};
use crate::encode::encode;
use crate::schema::{Custom, Field, Schema};
use crate::value::Value;

pub struct Checked {
    pub fields: &'static [Field],
    pub check: fn(&Value) -> Option<String>,
}

impl Custom for Checked {
    fn decode<'a>(&self, decoding: &Decoding, input: &'a JsonElement) -> DataResult<'a, Value> {
        json::map(input).flat_map(|members| self.decode_members(decoding, members))
    }

    fn decode_members<'a>(
        &self,
        decoding: &Decoding,
        members: &'a Members,
    ) -> DataResult<'a, Value> {
        record(decoding, self.fields, members).flat_map(|value| match (self.check)(&value) {
            None => DataResult::Success(value),
            Some(message) => DataResult::error(move || message),
        })
    }

    fn encode(&self, value: &Value) -> Tag {
        encode(&Schema::Record(self.fields), value)
    }
}

pub struct Validated {
    pub inner: &'static Schema,
    pub check: fn(&Value) -> Option<String>,
}

impl Custom for Validated {
    fn decode<'a>(&self, decoding: &Decoding, input: &'a JsonElement) -> DataResult<'a, Value> {
        crate::decode::decode(decoding, self.inner, input).flat_map(|value| {
            match (self.check)(&value) {
                None => DataResult::Success(value),
                Some(message) => DataResult::error(move || message),
            }
        })
    }

    fn encode(&self, value: &Value) -> Tag {
        encode(self.inner, value)
    }
}

pub fn vertical(value: &Value) -> Option<String> {
    (!matches!(value.text(), "up" | "down")).then(|| "Expected a vertical direction".to_owned())
}

pub fn non_empty_set(value: &Value) -> Option<String> {
    matches!(value, Value::List(items) | Value::Direct(items) if items.is_empty())
        .then(|| "List must have contents".to_owned())
}
