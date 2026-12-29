use calcite_codec::{DataResult, field, map, string};
use calcite_nbt::Tag;
use calcite_protocol::play;
use calcite_world::identifier_key;

use super::super::component::{
    Component, Decoding, Style, decode, decode_style, encode, encode_style,
};
use super::super::text::compound;

const TYPE: &str = "type";
const REGISTRY: &str = "minecraft:number_format_type";
const VALUE: &str = "value";
const NAMESPACE: &str = "minecraft:";
const BLANK: &str = "blank";
const STYLED: &str = "styled";
const FIXED: &str = "fixed";

#[derive(Clone, Debug, PartialEq)]
pub enum NumberFormat {
    Blank,
    Styled(Style),
    Fixed(Component),
}

impl NumberFormat {
    pub fn wire(&self) -> play::NumberFormat {
        match self {
            NumberFormat::Blank => play::NumberFormat::Blank,
            NumberFormat::Styled(style) => play::NumberFormat::Styled(encode_style(style)),
            NumberFormat::Fixed(contents) => play::NumberFormat::Fixed(encode(contents)),
        }
    }

    pub fn format(format: Option<&NumberFormat>, value: i32) -> Component {
        match format {
            None => Component::literal(value.to_string()),
            Some(NumberFormat::Blank) => Component::empty(),
            Some(NumberFormat::Fixed(contents)) => contents.clone(),
            Some(NumberFormat::Styled(style)) => {
                Component::literal(value.to_string()).with_style(style)
            }
        }
    }

    pub fn to_nbt(&self) -> Tag {
        let kind = |name: &str| (TYPE, Tag::String(format!("{NAMESPACE}{name}")));
        match self {
            NumberFormat::Blank => compound(vec![kind(BLANK)]),
            NumberFormat::Styled(style) => {
                let Tag::Compound(mut fields) = encode_style(style) else {
                    return compound(vec![kind(STYLED)]);
                };
                fields.insert(TYPE.to_owned(), kind(STYLED).1);
                Tag::Compound(fields.into_java_order())
            }
            NumberFormat::Fixed(contents) => compound(vec![kind(FIXED), (VALUE, encode(contents))]),
        }
    }

    pub fn decode<'a>(decoding: &Decoding, tag: &'a Tag) -> DataResult<'a, NumberFormat> {
        map(tag).flat_map(|fields| {
            let kind = field(fields, TYPE, |kind| {
                string(kind).flat_map(|kind| {
                    identifier_key(&kind).map_or_else(
                        |error| DataResult::error(move || error),
                        DataResult::Success,
                    )
                })
            });
            kind.flat_map(|kind| match kind.strip_prefix(NAMESPACE) {
                Some(BLANK) => DataResult::Success(NumberFormat::Blank),
                Some(STYLED) => decode_style(decoding, fields).map(NumberFormat::Styled),
                Some(FIXED) => {
                    field(fields, VALUE, |value| decode(decoding, value)).map(NumberFormat::Fixed)
                }
                _ => {
                    DataResult::error(move || format!("Unknown registry key in {REGISTRY}: {kind}"))
                }
            })
        })
    }
}
