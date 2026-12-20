use super::common::{ASSET_ID, SOUND_EVENT};
use crate::schema::{
    NON_NEGATIVE_FLOAT, NON_NEGATIVE_INT, POSITIVE_FLOAT, Preset, Schema, always, defaulted,
    int_range, optional, required,
};

pub const BANNER_PATTERN: Schema =
    Schema::Record(&[ASSET_ID, required("translation_key", &Schema::String)]);

pub const DECORATED_POT_PATTERN: Schema = Schema::Record(&[ASSET_ID]);

pub const WORLD_CLOCK: Schema = Schema::Unit;

pub const TRIM_PATTERN: Schema = Schema::Record(&[
    ASSET_ID,
    required("description", &Schema::Text),
    always("decal", &Schema::Bool, Preset::Bool(false)),
]);

pub const TRIM_MATERIAL: Schema = Schema::Record(&[
    required("palette_id", &Schema::Identifier),
    required("description", &Schema::Text),
]);

const COMPARATOR_OUTPUT: Schema = int_range(0, 15);

pub const JUKEBOX_SONG: Schema = Schema::Record(&[
    required("sound_event", &SOUND_EVENT),
    required("description", &Schema::Text),
    required("length_in_seconds", &POSITIVE_FLOAT),
    required("comparator_output", &COMPARATOR_OUTPUT),
]);

pub const INSTRUMENT: Schema = Schema::Record(&[
    required("sound_event", &SOUND_EVENT),
    required("use_duration", &NON_NEGATIVE_FLOAT),
    required("range", &POSITIVE_FLOAT),
    defaulted("durability_damage", &NON_NEGATIVE_INT, Preset::Int(0)),
    required("description", &Schema::Text),
]);

const PAINTING_SIDE: Schema = int_range(1, 16);

pub const PAINTING_VARIANT: Schema = Schema::Record(&[
    required("width", &PAINTING_SIDE),
    required("height", &PAINTING_SIDE),
    ASSET_ID,
    optional("title", &Schema::Text),
    optional("author", &Schema::Text),
]);
