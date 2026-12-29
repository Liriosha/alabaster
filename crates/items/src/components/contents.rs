use super::shared::{
    BLOCK_POS, BOOL, DYE_COLOR, FIXED_INT, IDENTIFIER, INT, LONG, NON_NEGATIVE_FLOAT,
    NON_NEGATIVE_INT, PLAYER_NAME, POSITIVE_FLOAT, SOUND_EVENT, STRING, STRINGS, TEMPLATE, TEXT,
    UNSIGNED_BYTE, UUID, holder_set, unfiltered,
};
use crate::custom::{Container, DebugStick, TypedEntityData};
use crate::json_length::json_length;
use crate::schema::{
    EnumWire, Preset, Schema, always, defaulted, inline, list, list_up_to, optional, required,
    string,
};
use crate::value::Value;

const BOOK_PAGE_LENGTH: usize = 32767;

static PAGE: Schema = string(1024);
static BOOK_TEXT: Schema = Schema::Checked {
    inner: &TEXT,
    check: fits_book_page,
};

fn fits_book_page(text: &Value) -> Result<(), String> {
    match text {
        Value::Nbt(text) if json_length(text) > BOOK_PAGE_LENGTH => Err(format!(
            "Component was too large: greater than max size {BOOK_PAGE_LENGTH}"
        )),
        _ => Ok(()),
    }
}
static TITLE: Schema = string(32);

pub static WRITABLE_BOOK_CONTENT: Schema = Schema::Record(&[defaulted(
    "pages",
    &list_up_to(
        &Schema::Either {
            first: &Schema::Record(&[required("raw", &PAGE), optional("filtered", &PAGE)]),
            second: &Schema::Lift {
                inner: &PAGE,
                into: unfiltered,
            },
            tagged: false,
        },
        100,
    ),
    Preset::EmptyList,
)]);

pub static WRITTEN_BOOK_CONTENT: Schema = Schema::Record(&[
    required(
        "title",
        &Schema::Either {
            first: &Schema::Record(&[required("raw", &TITLE), optional("filtered", &TITLE)]),
            second: &Schema::Lift {
                inner: &TITLE,
                into: unfiltered,
            },
            tagged: false,
        },
    ),
    required("author", &STRING),
    defaulted(
        "generation",
        &crate::schema::int_range(0, 3),
        Preset::Int(0),
    ),
    defaulted(
        "pages",
        &list(&Schema::Either {
            first: &Schema::Record(&[
                required("raw", &BOOK_TEXT),
                optional("filtered", &BOOK_TEXT),
            ]),
            second: &Schema::Lift {
                inner: &BOOK_TEXT,
                into: unfiltered,
            },
            tagged: false,
        }),
        Preset::EmptyList,
    ),
    defaulted("resolved", &BOOL, Preset::Bool(false)),
]);

pub static TRIM_MATERIAL: Schema = Schema::Holder {
    registry: "minecraft:trim_material",
    inline: &Schema::Record(&[
        required("palette_id", &IDENTIFIER),
        required("description", &TEXT),
    ]),
};

pub static TRIM_PATTERN: Schema = Schema::Holder {
    registry: "minecraft:trim_pattern",
    inline: &Schema::Record(&[
        required("asset_id", &IDENTIFIER),
        required("description", &TEXT),
        always("decal", &BOOL, Preset::Bool(false)),
    ]),
};

pub static TRIM: Schema = Schema::Record(&[
    required("material", &TRIM_MATERIAL),
    required("pattern", &TRIM_PATTERN),
]);

pub static DEBUG_STICK_STATE: Schema = Schema::Custom(&DebugStick);

pub static ENTITY_DATA: Schema = Schema::Custom(&TypedEntityData {
    registry: "minecraft:entity_type",
});

pub static BLOCK_ENTITY_DATA: Schema = Schema::Custom(&TypedEntityData {
    registry: "minecraft:block_entity_type",
});

pub static INSTRUMENT: Schema = Schema::Holder {
    registry: "minecraft:instrument",
    inline: &Schema::Record(&[
        required("sound_event", &SOUND_EVENT),
        required("use_duration", &NON_NEGATIVE_FLOAT),
        required("range", &POSITIVE_FLOAT),
        defaulted("durability_damage", &NON_NEGATIVE_INT, Preset::Int(0)),
        required("description", &TEXT),
    ]),
};

pub static JUKEBOX_PLAYABLE: Schema = Schema::Reference {
    registry: "minecraft:jukebox_song",
    holder: true,
};

pub static RECIPES: Schema = list(&IDENTIFIER);

pub static LODESTONE_TRACKER: Schema = Schema::Record(&[
    optional(
        "target",
        &Schema::Record(&[
            required("dimension", &IDENTIFIER),
            required("pos", &BLOCK_POS),
        ]),
    ),
    defaulted("tracked", &BOOL, Preset::Bool(true)),
]);

pub static FIREWORK_EXPLOSION: Schema = Schema::Record(&[
    required(
        "shape",
        &Schema::Enum(
            &[
                ("small_ball", 0),
                ("large_ball", 1),
                ("star", 2),
                ("creeper", 3),
                ("burst", 4),
            ],
            EnumWire::Zero,
        ),
    ),
    defaulted("colors", &list(&FIXED_INT), Preset::EmptyList),
    defaulted("fade_colors", &list(&FIXED_INT), Preset::EmptyList),
    defaulted("has_trail", &BOOL, Preset::Bool(false)),
    defaulted("has_twinkle", &BOOL, Preset::Bool(false)),
]);

pub static FIREWORKS: Schema = Schema::Record(&[
    defaulted("flight_duration", &UNSIGNED_BYTE, Preset::Int(0)),
    defaulted(
        "explosions",
        &list_up_to(&FIREWORK_EXPLOSION, 256),
        Preset::EmptyList,
    ),
]);

const MAX_PROPERTIES: usize = 16;

static PROPERTY: Schema = Schema::Record(&[
    required("name", &string(64)),
    required("value", &string(32767)),
    optional("signature", &string(1024)),
]);

static PROPERTY_MAP: Schema = Schema::Lift {
    inner: &Schema::Legacy {
        legacy: &Schema::Lift {
            inner: &Schema::Map {
                key: &STRING,
                value: &STRINGS,
            },
            into: properties_from_map,
        },
        inner: &list_up_to(&PROPERTY, MAX_PROPERTIES),
    },
    into: grouped_properties,
};

fn properties_from_map(map: Value) -> Result<Value, String> {
    let Value::Map(entries) = map else {
        unreachable!("legacy properties are a map");
    };
    if entries.len() > MAX_PROPERTIES {
        return Err(format!(
            "Cannot have more than {MAX_PROPERTIES} properties, but was {}",
            entries.len()
        ));
    }
    let mut properties = Vec::new();
    for (name, values) in entries {
        let Value::List(values) = values else {
            unreachable!("legacy property values are a list");
        };
        for value in values {
            properties.push(Value::Record(vec![name.clone(), value, Value::Absent]));
        }
    }
    Ok(Value::List(properties))
}

fn grouped_properties(properties: Value) -> Result<Value, String> {
    let Value::List(properties) = properties else {
        unreachable!("properties are a list");
    };
    let mut groups: Vec<Vec<Value>> = Vec::new();
    for property in properties {
        match groups
            .iter_mut()
            .find(|group| group[0].field(0) == property.field(0))
        {
            Some(group) => group.push(property),
            None => groups.push(vec![property]),
        }
    }
    Ok(Value::List(groups.into_iter().flatten().collect()))
}

pub static PROFILE: Schema = Schema::Either {
    first: &Schema::Record(&[
        inline(&Schema::Either {
            first: &Schema::Record(&[
                required("id", &UUID),
                required("name", &PLAYER_NAME),
                defaulted("properties", &PROPERTY_MAP, Preset::EmptyList),
            ]),
            second: &Schema::Record(&[
                optional("name", &PLAYER_NAME),
                optional("id", &UUID),
                defaulted("properties", &PROPERTY_MAP, Preset::EmptyList),
            ]),
            tagged: true,
        }),
        inline(&Schema::Record(&[
            optional("texture", &IDENTIFIER),
            optional("cape", &IDENTIFIER),
            optional("elytra", &IDENTIFIER),
            optional(
                "model",
                &Schema::Enum(&[("wide", 0), ("slim", 1)], EnumWire::Bool),
            ),
        ])),
    ]),
    second: &Schema::Lift {
        inner: &PLAYER_NAME,
        into: named_profile,
    },
    tagged: false,
};

fn named_profile(name: Value) -> Result<Value, String> {
    Ok(Value::Record(vec![
        Value::Choice(
            1,
            Box::new(Value::Record(vec![
                name,
                Value::Absent,
                Value::List(Vec::new()),
            ])),
        ),
        Value::Record(vec![Value::Absent; 4]),
    ]))
}

pub static BANNER_PATTERNS: Schema = list(&Schema::Record(&[
    required(
        "pattern",
        &Schema::Holder {
            registry: "minecraft:banner_pattern",
            inline: &Schema::Record(&[
                required("asset_id", &IDENTIFIER),
                required("translation_key", &STRING),
            ]),
        },
    ),
    required("color", &DYE_COLOR),
]));

pub static POT_DECORATIONS: Schema = Schema::Record(&[
    optional("back", &TEMPLATE),
    optional("left", &TEMPLATE),
    optional("right", &TEMPLATE),
    optional("front", &TEMPLATE),
]);

pub static CONTAINER: Schema = Schema::Custom(&Container);

pub static BLOCK_STATE: Schema = Schema::Map {
    key: &STRING,
    value: &STRING,
};

pub static BEES: Schema = list(&Schema::Record(&[
    required("entity_data", &ENTITY_DATA),
    required("ticks_in_hive", &INT),
    required("min_ticks_in_hive", &INT),
]));

pub static CONTAINER_LOOT: Schema = Schema::Record(&[
    required("loot_table", &IDENTIFIER),
    defaulted("seed", &LONG, Preset::Long(0)),
]);

pub static BANNER_PATTERN_SET: Schema = holder_set("minecraft:banner_pattern");
