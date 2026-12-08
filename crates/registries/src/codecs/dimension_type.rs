use calcite_codec::DataResult;
use calcite_java::json::JsonElement;
use calcite_nbt::Tag;

use super::attributes::{ATTRIBUTES, NETWORK_ATTRIBUTES};
use super::int_providers::LIGHT_LEVEL_PROVIDER;
use crate::decode::{Decoding, decode};
use crate::encode::encode;
use crate::schema::{
    Custom, FLOAT, Field, Preset, Schema, codec_double_range, codec_int_range, defaulted,
    fixed_reference, inline, optional, required,
};
use crate::value::Value;

const MAX_Y: i32 = 2031;
const MIN_Y: i32 = -2032;
const Y_SIZE: i32 = 4064;

const COORDINATE_SCALE: Schema = codec_double_range(1.0E-5_f32 as f64, 3.0E7);
const MIN_Y_RANGE: Schema = codec_int_range(MIN_Y, MAX_Y);
const HEIGHT: Schema = codec_int_range(16, Y_SIZE);
const LOGICAL_HEIGHT: Schema = codec_int_range(0, Y_SIZE);
const BLOCK_LIGHT_LIMIT: Schema = codec_int_range(0, 15);
const MONSTER_SETTINGS: Schema = Schema::Record(&[
    required("monster_spawn_light_level", &LIGHT_LEVEL_PROVIDER),
    required("monster_spawn_block_light_limit", &BLOCK_LIGHT_LIMIT),
]);
const SKYBOXES: Schema = Schema::Enum(&["none", "overworld", "end"]);
const CARDINAL_LIGHTS: Schema = Schema::Enum(&["default", "nether"]);
const CLOCK: Schema = fixed_reference("minecraft:world_clock");
const EMPTY_MAP: Preset = Preset::Built(|| Value::Map(Vec::new()));
const EMPTY_SET: Preset = Preset::Built(|| Value::Direct(Vec::new()));

const fn fields(attributes: &'static Schema) -> [Field; 16] {
    [
        defaulted("has_fixed_time", &Schema::Bool, Preset::Bool(false)),
        required("has_skylight", &Schema::Bool),
        required("has_ceiling", &Schema::Bool),
        required("has_ender_dragon_fight", &Schema::Bool),
        required("coordinate_scale", &COORDINATE_SCALE),
        required("min_y", &MIN_Y_RANGE),
        required("height", &HEIGHT),
        required("logical_height", &LOGICAL_HEIGHT),
        required("infiniburn", &Schema::HolderSet("minecraft:block")),
        required("ambient_light", &FLOAT),
        inline(&MONSTER_SETTINGS),
        defaulted("skybox", &SKYBOXES, Preset::Str("overworld")),
        defaulted("cardinal_light", &CARDINAL_LIGHTS, Preset::Str("default")),
        defaulted("attributes", attributes, EMPTY_MAP),
        defaulted(
            "timelines",
            &Schema::HolderSet("minecraft:timeline"),
            EMPTY_SET,
        ),
        optional("default_clock", &CLOCK),
    ]
}

const DIRECT_FIELDS: Schema = Schema::Record(&fields(&ATTRIBUTES));
const NETWORK_FIELDS: Schema = Schema::Record(&fields(&NETWORK_ATTRIBUTES));

pub const MIN_Y_FIELD: usize = 5;
pub const HEIGHT_FIELD: usize = 6;
pub const LOGICAL_HEIGHT_FIELD: usize = 7;

pub struct DimensionType {
    fields: &'static Schema,
}

pub const DIMENSION_TYPE: Schema = Schema::Custom(&DimensionType {
    fields: &DIRECT_FIELDS,
});
pub const DIMENSION_TYPE_NETWORK: Schema = Schema::Custom(&DimensionType {
    fields: &NETWORK_FIELDS,
});

fn constructor_problem(value: &Value) -> Option<String> {
    let (min_y, height, logical_height) = (
        value.at(MIN_Y_FIELD).int(),
        value.at(HEIGHT_FIELD).int(),
        value.at(LOGICAL_HEIGHT_FIELD).int(),
    );
    if height < 16 {
        return Some("height has to be at least 16".to_owned());
    }
    if min_y + height > MAX_Y + 1 {
        return Some(format!(
            "min_y + height cannot be higher than: {}",
            MAX_Y + 1
        ));
    }
    if logical_height > height {
        return Some("logical_height cannot be higher than height".to_owned());
    }
    if height % 16 != 0 {
        return Some("height has to be multiple of 16".to_owned());
    }
    if min_y % 16 != 0 {
        return Some("min_y has to be a multiple of 16".to_owned());
    }
    None
}

impl Custom for DimensionType {
    fn decode<'a>(&self, decoding: &Decoding, input: &'a JsonElement) -> DataResult<'a, Value> {
        decode(decoding, self.fields, input).flat_map(move |value| {
            match constructor_problem(&value) {
                Some(problem) => DataResult::error(move || {
                    format!("Caught exception decoding {input}: {problem}")
                }),
                None => DataResult::Success(value),
            }
        })
    }

    fn encode(&self, value: &Value) -> Tag {
        encode(self.fields, value)
    }
}
