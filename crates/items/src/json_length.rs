use calcite_java::gson::push_string;
use calcite_java::{double_to_string, float_to_string};
use calcite_nbt::Tag;

const BRACKETS: usize = 2;
const COLON: usize = 1;

fn utf16_length(text: &str) -> usize {
    text.encode_utf16().count()
}

fn quoted_length(text: &str) -> usize {
    let mut quoted = String::new();
    push_string(&mut quoted, text, false);
    utf16_length(&quoted)
}

fn joined_length(lengths: impl Iterator<Item = usize>) -> usize {
    let (count, total): (usize, usize) =
        lengths.fold((0, 0), |(count, total), length| (count + 1, total + length));
    BRACKETS + total + count.saturating_sub(1)
}

pub fn json_length(tag: &Tag) -> usize {
    match tag {
        Tag::Byte(0) => "false".len(),
        Tag::Byte(_) => "true".len(),
        Tag::Short(value) => value.to_string().len(),
        Tag::Int(value) => value.to_string().len(),
        Tag::Long(value) => value.to_string().len(),
        Tag::Float(value) => float_to_string(*value).len(),
        Tag::Double(value) => double_to_string(*value).len(),
        Tag::String(text) => quoted_length(text),
        Tag::ByteArray(values) => joined_length(values.iter().map(|value| value.to_string().len())),
        Tag::IntArray(values) => joined_length(values.iter().map(|value| value.to_string().len())),
        Tag::LongArray(values) => joined_length(values.iter().map(|value| value.to_string().len())),
        Tag::List(values) => joined_length(values.iter().map(json_length)),
        Tag::Compound(fields) => joined_length(
            fields
                .iter()
                .map(|(key, value)| quoted_length(key) + COLON + json_length(value)),
        ),
    }
}
