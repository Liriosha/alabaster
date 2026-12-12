use calcite_codec::{DataResult, Either, either, json};
use calcite_java::json::JsonElement;
use calcite_nbt::Tag;

use crate::decode::Decoding;
use crate::schema::Custom;
use crate::value::Value;

pub struct Color {
    channels: usize,
}

pub const RGB: Color = Color { channels: 3 };
pub const ARGB: Color = Color { channels: 4 };

fn as_8_bit(value: f32) -> u32 {
    ((value * 255.0).floor() as i32) as u32 & 0xFF
}

fn from_8_bit(value: u32) -> f32 {
    (value & 0xFF) as f32 / 255.0
}

impl Color {
    fn digits(&self) -> usize {
        self.channels * 2
    }

    fn channels_of(&self, color: i32) -> Vec<f32> {
        let color = color as u32;
        let rgb = [
            from_8_bit(color >> 16),
            from_8_bit(color >> 8),
            from_8_bit(color),
        ];
        let mut channels = rgb.to_vec();
        if self.channels == 4 {
            channels.push(from_8_bit(color >> 24));
        }
        channels
    }

    fn to_int(&self, channels: &[f32]) -> u32 {
        let alpha = if self.channels == 4 {
            as_8_bit(channels[3])
        } else {
            0
        };
        alpha << 24
            | as_8_bit(channels[0]) << 16
            | as_8_bit(channels[1]) << 8
            | as_8_bit(channels[2])
    }

    fn hex<'a>(&self, input: &'a JsonElement) -> DataResult<'a, Vec<f32>> {
        let digits = self.digits();
        json::string(input).flat_map(move |text| {
            let Some(hex) = text.strip_prefix('#') else {
                return DataResult::fixed("Hex color must begin with #");
            };
            let found = text.encode_utf16().count() - 1;
            if found != digits {
                return DataResult::error(move || {
                    format!("Hex color is wrong size, expected {digits} digits but got {found}")
                });
            }
            match u64::from_str_radix(hex, 16) {
                Ok(value) if hex.bytes().all(|byte| byte.is_ascii_hexdigit()) => {
                    let color = if digits == 6 {
                        value as u32 | 0xFF00_0000
                    } else {
                        value as u32
                    };
                    DataResult::Success(self.channels_of(color as i32))
                }
                _ => DataResult::error(move || format!("Invalid color value: {text}")),
            }
        })
    }

    fn vector<'a>(&self, input: &'a JsonElement) -> DataResult<'a, Vec<f32>> {
        let size = self.channels;
        json::list(input, json::float).flat_map(move |values| {
            if values.len() == size {
                return DataResult::Success(values);
            }
            let message = move || format!("Input is not a list of {size} elements");
            if values.len() > size {
                DataResult::Error(
                    calcite_codec::Message::new(message),
                    Some(values[..size].to_vec()),
                )
            } else {
                DataResult::error(message)
            }
        })
    }

    fn numeric<'a>(&self, input: &'a JsonElement) -> DataResult<'a, Vec<f32>> {
        either(self.vector(input), || {
            json::int(input).map(|color| self.channels_of(color))
        })
        .map(Either::unwrap)
    }
}

impl Custom for Color {
    fn decode<'a>(&self, _: &Decoding, input: &'a JsonElement) -> DataResult<'a, Value> {
        either(self.hex(input), || self.numeric(input))
            .map(|found| Value::List(found.unwrap().into_iter().map(Value::Float).collect()))
    }

    fn encode(&self, value: &Value) -> Tag {
        let channels: Vec<f32> = value.items().iter().map(Value::float).collect();
        let color = self.to_int(&channels);
        let masked = if self.channels == 3 {
            color & 0x00FF_FFFF
        } else {
            color
        };
        Tag::String(format!("#{:0width$x}", masked, width = self.digits()))
    }
}

pub struct IntColor;

pub const STRING_RGB_COLOR: crate::schema::Schema = crate::schema::Schema::Custom(&IntColor);

impl Custom for IntColor {
    fn decode<'a>(&self, decoding: &Decoding, input: &'a JsonElement) -> DataResult<'a, Value> {
        Custom::decode(&RGB, decoding, input).map(|channels| {
            let floats: Vec<f32> = channels.items().iter().map(Value::float).collect();
            Value::Int((0xFF00_0000 | RGB.to_int(&floats)) as i32)
        })
    }

    fn encode(&self, value: &Value) -> Tag {
        Tag::String(format!("#{:06x}", value.int() as u32 & 0x00FF_FFFF))
    }
}
