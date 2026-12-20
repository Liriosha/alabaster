use crate::schema::{FLOAT, Preset, Schema, defaulted, required};

pub const SCALING: &[&str] = &["never", "when_caused_by_living_non_player", "always"];
pub const EFFECTS: &[&str] = &[
    "hurt", "thorns", "drowning", "burning", "poking", "freezing",
];
pub const DEATH_MESSAGES: &[&str] = &["default", "fall_variants", "intentional_game_design"];

pub const DAMAGE_TYPE: Schema = Schema::Record(&[
    required("message_id", &Schema::String),
    required("scaling", &Schema::Enum(SCALING)),
    required("exhaustion", &FLOAT),
    defaulted("effects", &Schema::Enum(EFFECTS), Preset::Str("hurt")),
    defaulted(
        "death_message_type",
        &Schema::Enum(DEATH_MESSAGES),
        Preset::Str("default"),
    ),
]);
