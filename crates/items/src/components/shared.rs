use crate::custom::Color;
use crate::schema::{
    Case, Check, DispatchKey, EnumWire, IntWire, Preset, Schema, StringRule, checked_float,
    checked_int, defaulted, fallback, inline, int_range, lenient, list, list_up_to, optional,
    reference, required, string,
};
use crate::value::{Patch, Value};

pub static UNIT: Schema = Schema::Unit;
pub static BOOL: Schema = Schema::Bool;
pub static INT: Schema = int_range(i32::MIN, i32::MAX);
pub static FIXED_INT: Schema = Schema::Int {
    min: i32::MIN,
    max: i32::MAX,
    wire: IntWire::Fixed,
    check: Check::Within,
};
pub static NON_NEGATIVE_INT: Schema = checked_int(0, i32::MAX, Check::NonNegative);
pub static POSITIVE_INT: Schema = checked_int(1, i32::MAX, Check::Positive);
pub static UNSIGNED_BYTE: Schema = Schema::UnsignedByte;
pub static LONG: Schema = Schema::Long;
pub static FLOAT: Schema = Schema::Float(None);
pub static NON_NEGATIVE_FLOAT: Schema = checked_float(0.0, f32::MAX, false, Check::NonNegative);
pub static POSITIVE_FLOAT: Schema = checked_float(0.0, f32::MAX, true, Check::Positive);
pub static UNIT_FLOAT: Schema = checked_float(0.0, 1.0, false, Check::Within);
pub static OUTSIDE_UNIT_FLOAT: Schema = checked_float(0.0, 1.0, false, Check::Outside);
pub static DOUBLE: Schema = Schema::Double;
pub static STRING: Schema = string(usize::MAX);
pub static STRINGS: Schema = list(&STRING);
pub static IDENTIFIER: Schema = Schema::Identifier;
pub static TEXT: Schema = Schema::Text;
pub static COMPOUND: Schema = Schema::Compound {
    flattened_first: false,
};
pub static LENIENT_COMPOUND: Schema = Schema::Compound {
    flattened_first: true,
};
pub static ITEM: Schema = Schema::Item;
pub static PATCH: Schema = Schema::Components { exact: false };
pub static EXACT_COMPONENTS: Schema = Schema::Components { exact: true };
pub static RGB: Schema = Schema::Custom(&Color { alpha: false });
pub static ARGB: Schema = Schema::Custom(&Color { alpha: true });
pub static NO_FIELDS: Schema = Schema::Record(&[]);
pub static PLAYER_NAME: Schema = Schema::String {
    max: 16,
    rule: StringRule::PlayerName,
};
pub static UUID: Schema = Schema::Ints {
    len: 4,
    packed: false,
};
pub static BLOCK_POS: Schema = Schema::Ints {
    len: 3,
    packed: true,
};

pub static DYE_COLOR: Schema = Schema::Enum(
    &[
        ("white", 0),
        ("orange", 1),
        ("magenta", 2),
        ("light_blue", 3),
        ("yellow", 4),
        ("lime", 5),
        ("pink", 6),
        ("gray", 7),
        ("light_gray", 8),
        ("cyan", 9),
        ("purple", 10),
        ("blue", 11),
        ("brown", 12),
        ("green", 13),
        ("red", 14),
        ("black", 15),
    ],
    EnumWire::Zero,
);
pub const BLACK: u16 = 15;

pub static EQUIPMENT_SLOT: Schema = Schema::Enum(
    &[
        ("mainhand", 0),
        ("feet", 1),
        ("legs", 2),
        ("chest", 3),
        ("head", 4),
        ("offhand", 5),
        ("body", 6),
        ("saddle", 7),
    ],
    EnumWire::Zero,
);

pub static SOUND_EVENT: Schema = Schema::Holder {
    registry: "minecraft:sound_event",
    inline: &Schema::Record(&[required("sound_id", &IDENTIFIER), lenient("range", &FLOAT)]),
};

pub static MOB_EFFECT: Schema = Schema::Record(&[
    required("id", &reference("minecraft:mob_effect")),
    inline(&EFFECT_DETAILS),
]);
static EFFECT_DETAILS: Schema = Schema::Record(&[
    defaulted("amplifier", &UNSIGNED_BYTE, Preset::Int(0)),
    defaulted("duration", &INT, Preset::Int(0)),
    defaulted("ambient", &BOOL, Preset::Bool(false)),
    defaulted("show_particles", &BOOL, Preset::Bool(true)),
    fallback("show_icon", &BOOL, 3),
    optional("hidden_effect", &EFFECT_DETAILS),
]);
pub static MOB_EFFECTS: Schema = list(&MOB_EFFECT);

pub static CONSUME_EFFECT: Schema = Schema::Dispatch {
    key: "type",
    by: DispatchKey::Registry("minecraft:consume_effect_type"),
    cases: &[
        Case {
            name: "minecraft:apply_effects",
            wire: 0,
            body: &Schema::Record(&[
                required("effects", &MOB_EFFECTS),
                defaulted("probability", &OUTSIDE_UNIT_FLOAT, Preset::Float(1.0)),
            ]),
        },
        Case {
            name: "minecraft:remove_effects",
            wire: 1,
            body: &Schema::Record(&[required(
                "effects",
                &Schema::HolderSet {
                    registry: "minecraft:mob_effect",
                },
            )]),
        },
        Case {
            name: "minecraft:clear_all_effects",
            wire: 2,
            body: &NO_FIELDS,
        },
        Case {
            name: "minecraft:teleport_randomly",
            wire: 3,
            body: &Schema::Record(&[
                defaulted("diameter", &POSITIVE_FLOAT, Preset::Float(16.0)),
                defaulted("directional_particles", &BOOL, Preset::Bool(true)),
            ]),
        },
        Case {
            name: "minecraft:play_sound",
            wire: 4,
            body: &Schema::Record(&[required("sound", &SOUND_EVENT)]),
        },
    ],
};
pub static CONSUME_EFFECTS: Schema = list(&CONSUME_EFFECT);

pub static STACK_COUNT: Schema = int_range(1, 99);
pub static TEMPLATE_MAP: Schema = Schema::Record(&[
    required("id", &ITEM),
    defaulted("count", &STACK_COUNT, Preset::Int(1)),
    defaulted("components", &PATCH, Preset::EmptyPatch),
]);
pub static TEMPLATE: Schema = Schema::Either {
    first: &TEMPLATE_MAP,
    second: &Schema::Lift {
        inner: &ITEM,
        into: bare_template,
    },
    tagged: false,
};
pub static TEMPLATES: Schema = list(&TEMPLATE);

fn bare_template(item: Value) -> Result<Value, String> {
    Ok(Value::Record(vec![
        item,
        Value::Int(1),
        Value::Patch(Patch::default()),
    ]))
}

pub static LORE: Schema = list_up_to(&TEXT, 256);

pub fn unfiltered(raw: Value) -> Result<Value, String> {
    Ok(Value::Record(vec![raw, Value::Absent]))
}

pub fn empty_map() -> Value {
    Value::Map(Vec::new())
}

pub const fn holder_set(registry: &'static str) -> Schema {
    Schema::HolderSet { registry }
}
