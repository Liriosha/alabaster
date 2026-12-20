use super::common::{EMPTY_STYLE, STYLE};
use crate::schema::{Schema, defaulted, list, required};

const PARAMETERS: &[&str] = &["sender", "target", "content"];
const PARAMETER_LIST: Schema = list(&Schema::Enum(PARAMETERS));

const DECORATION: Schema = Schema::Record(&[
    required("translation_key", &Schema::String),
    required("parameters", &PARAMETER_LIST),
    defaulted("style", &STYLE, EMPTY_STYLE),
]);

pub const CHAT_TYPE: Schema = Schema::Record(&[
    required("chat", &DECORATION),
    required("narration", &DECORATION),
]);
