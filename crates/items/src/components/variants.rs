use super::shared::{BLACK, BOOL, DYE_COLOR, FIXED_INT, FLOAT, IDENTIFIER, TEXT, holder_set};
use crate::schema::{
    Bounds, EnumWire, ListShape, Preset, Schema, always, float_range, lenient, required,
};
use crate::value::Value;

static RESOLVABLE_INT: Schema = Schema::Either {
    first: &FIXED_INT,
    second: &IDENTIFIER,
    tagged: true,
};

static RESOLVABLE_FLOAT: Schema = Schema::Either {
    first: &FLOAT,
    second: &IDENTIFIER,
    tagged: true,
};

pub static COMPOSTABLE: Schema = Schema::Record(&[required("layers", &RESOLVABLE_INT)]);

pub static COOKING_FUEL: Schema = Schema::Record(&[
    required("burn_time", &RESOLVABLE_INT),
    required("speed_multiplier", &RESOLVABLE_FLOAT),
]);

pub static BREWING_FUEL: Schema = Schema::Record(&[
    required("uses", &RESOLVABLE_INT),
    required("speed_multiplier", &RESOLVABLE_FLOAT),
]);

pub static MOB_VISIBILITY: Schema = Schema::Record(&[
    required(
        "targeting_entity_types",
        &holder_set("minecraft:entity_type"),
    ),
    required("visibility", &float_range(0.0, 10.0)),
]);

pub static FOX: Schema = Schema::Enum(&[("red", 0), ("snow", 1)], EnumWire::Zero);
pub static SALMON: Schema = Schema::Enum(
    &[("small", 0), ("medium", 1), ("large", 2)],
    EnumWire::Clamp,
);
pub static PARROT: Schema = Schema::Enum(
    &[
        ("red_blue", 0),
        ("blue", 1),
        ("green", 2),
        ("yellow_blue", 3),
        ("gray", 4),
    ],
    EnumWire::Clamp,
);
pub static TROPICAL_FISH_PATTERN: Schema = Schema::Enum(
    &[
        ("kob", 0),
        ("sunstreak", 256),
        ("snooper", 512),
        ("dasher", 768),
        ("brinely", 1024),
        ("spotty", 1280),
        ("flopper", 1),
        ("stripey", 257),
        ("glitter", 513),
        ("blockfish", 769),
        ("betty", 1025),
        ("clayfish", 1281),
    ],
    EnumWire::Zero,
);
pub static MOOSHROOM: Schema = Schema::Enum(&[("red", 0), ("brown", 1)], EnumWire::Clamp);
pub static RABBIT: Schema = Schema::Enum(
    &[
        ("brown", 0),
        ("white", 1),
        ("black", 2),
        ("white_splotched", 3),
        ("gold", 4),
        ("salt", 5),
        ("evil", 99),
    ],
    EnumWire::Zero,
);
pub static HORSE: Schema = Schema::Enum(
    &[
        ("white", 0),
        ("creamy", 1),
        ("chestnut", 2),
        ("brown", 3),
        ("black", 4),
        ("gray", 5),
        ("dark_brown", 6),
    ],
    EnumWire::Wrap,
);
pub static LLAMA: Schema = Schema::Enum(
    &[("creamy", 0), ("white", 1), ("brown", 2), ("gray", 3)],
    EnumWire::Clamp,
);
pub static AXOLOTL: Schema = Schema::Enum(
    &[
        ("lucy", 0),
        ("wild", 1),
        ("gold", 2),
        ("cyan", 3),
        ("blue", 4),
    ],
    EnumWire::Zero,
);

pub static PAINTING: Schema = Schema::Reference {
    registry: "minecraft:painting_variant",
    holder: true,
};

static SIGN_LINES: Schema = Schema::List(ListShape {
    element: &TEXT,
    min: 4,
    max: 4,
    bounds: Bounds::Exact(4),
    distinct: false,
    counted: false,
});

pub static SIGN_TEXT: Schema = Schema::Lift {
    inner: &Schema::Record(&[
        required("messages", &SIGN_LINES),
        lenient("filtered_messages", &SIGN_LINES),
        always("color", &DYE_COLOR, Preset::Enum(BLACK)),
        always("has_glowing_text", &BOOL, Preset::Bool(false)),
    ]),
    into: unfiltered_sign,
};

fn unfiltered_sign(sign: Value) -> Result<Value, String> {
    let Value::Record(mut fields) = sign else {
        unreachable!("sign text is a record");
    };
    if fields[1] == fields[0] {
        fields[1] = Value::Absent;
    }
    Ok(Value::Record(fields))
}
