use calcite_nbt::Tag;

use crate::components::shared::{BOOL, DOUBLE, IDENTIFIER, STRING, TEXT, holder_set};
use crate::components::{INT_BOUNDS, ITEM_PREDICATE};
use crate::matching::{IntRange, ItemTest, item_predicate, optional_bool, optional_holders};
use crate::schema::{EnumWire, Preset, Schema, defaulted, list, optional, reference, required};
use crate::value::Value;

pub(crate) const CONTAINER: &str = "minecraft:container";
pub(crate) const BUNDLE_CONTENTS: &str = "minecraft:bundle_contents";
pub(crate) const FIREWORKS: &str = "minecraft:fireworks";
pub(crate) const WRITABLE_BOOK: &str = "minecraft:writable_book_content";
pub(crate) const WRITTEN_BOOK: &str = "minecraft:written_book_content";
pub(crate) const ATTRIBUTE_MODIFIERS: &str = "minecraft:attribute_modifiers";
pub(crate) const POTION_CONTENTS: &str = "minecraft:potion_contents";
const ATTRIBUTES: &str = "minecraft:attribute";
const POTIONS: &str = "minecraft:potion";
const MOB_EFFECTS: &str = "minecraft:mob_effect";

static DOUBLE_RECORD: Schema =
    Schema::Record(&[optional("min", &DOUBLE), optional("max", &DOUBLE)]);
static DOUBLE_FORMS: Schema = Schema::Either {
    first: &DOUBLE_RECORD,
    second: &Schema::Lift {
        inner: &DOUBLE,
        into: exactly,
    },
    tagged: false,
};
static DOUBLE_BOUNDS: Schema = Schema::Lift {
    inner: &DOUBLE_FORMS,
    into: unswapped,
};

static ITEM_COUNT: Schema = Schema::Record(&[
    required("test", &ITEM_PREDICATE),
    required("count", &INT_BOUNDS),
]);
static ITEM_COLLECTION: Schema = Schema::Record(&[
    optional("contains", &list(&ITEM_PREDICATE)),
    optional("count", &list(&ITEM_COUNT)),
    optional("size", &INT_BOUNDS),
]);
static ITEMS_PREDICATE: Schema = Schema::Record(&[optional("items", &ITEM_COLLECTION)]);

static SHAPES: Schema = Schema::Enum(
    &[
        ("small_ball", 0),
        ("large_ball", 1),
        ("star", 2),
        ("creeper", 3),
        ("burst", 4),
    ],
    EnumWire::Zero,
);
static EXPLOSION_TEST: Schema = Schema::Record(&[
    optional("shape", &SHAPES),
    optional("has_twinkle", &BOOL),
    optional("has_trail", &BOOL),
]);
static EXPLOSION_COUNT: Schema = Schema::Record(&[
    required("test", &EXPLOSION_TEST),
    required("count", &INT_BOUNDS),
]);
static EXPLOSION_COLLECTION: Schema = Schema::Record(&[
    optional("contains", &list(&EXPLOSION_TEST)),
    optional("count", &list(&EXPLOSION_COUNT)),
    optional("size", &INT_BOUNDS),
]);
static FIREWORKS_PREDICATE: Schema = Schema::Record(&[
    optional("explosions", &EXPLOSION_COLLECTION),
    defaulted(
        "flight_duration",
        &INT_BOUNDS,
        Preset::Built(crate::components::any_bounds),
    ),
]);

static PAGE_COUNT: Schema =
    Schema::Record(&[required("test", &STRING), required("count", &INT_BOUNDS)]);
static PAGE_COLLECTION: Schema = Schema::Record(&[
    optional("contains", &list(&STRING)),
    optional("count", &list(&PAGE_COUNT)),
    optional("size", &INT_BOUNDS),
]);
static WRITABLE_PREDICATE: Schema = Schema::Record(&[optional("pages", &PAGE_COLLECTION)]);

static TEXT_COUNT: Schema =
    Schema::Record(&[required("test", &TEXT), required("count", &INT_BOUNDS)]);
static TEXT_COLLECTION: Schema = Schema::Record(&[
    optional("contains", &list(&TEXT)),
    optional("count", &list(&TEXT_COUNT)),
    optional("size", &INT_BOUNDS),
]);
static WRITTEN_PREDICATE: Schema = Schema::Record(&[
    optional("pages", &TEXT_COLLECTION),
    optional("author", &STRING),
    optional("title", &STRING),
    defaulted(
        "generation",
        &INT_BOUNDS,
        Preset::Built(crate::components::any_bounds),
    ),
    optional("resolved", &BOOL),
]);

static OPERATIONS: Schema = Schema::Enum(
    &[
        ("add_value", 0),
        ("add_multiplied_base", 1),
        ("add_multiplied_total", 2),
    ],
    EnumWire::Zero,
);
static SLOT_GROUPS: Schema = Schema::Enum(
    &[
        ("any", 0),
        ("mainhand", 1),
        ("offhand", 2),
        ("hand", 3),
        ("feet", 4),
        ("legs", 5),
        ("chest", 6),
        ("head", 7),
        ("armor", 8),
        ("body", 9),
        ("saddle", 10),
    ],
    EnumWire::Zero,
);
static MODIFIER_TEST: Schema = Schema::Record(&[
    optional("attribute", &holder_set(ATTRIBUTES)),
    optional("id", &IDENTIFIER),
    defaulted(
        "amount",
        &DOUBLE_BOUNDS,
        Preset::Built(crate::components::any_bounds),
    ),
    optional("operation", &OPERATIONS),
    optional("slot", &SLOT_GROUPS),
]);
static MODIFIER_COUNT: Schema = Schema::Record(&[
    required("test", &MODIFIER_TEST),
    required("count", &INT_BOUNDS),
]);
static MODIFIER_COLLECTION: Schema = Schema::Record(&[
    optional("contains", &list(&MODIFIER_TEST)),
    optional("count", &list(&MODIFIER_COUNT)),
    optional("size", &INT_BOUNDS),
]);
static MODIFIERS_PREDICATE: Schema = Schema::Record(&[optional("modifiers", &MODIFIER_COLLECTION)]);

static EFFECT_TEST: Schema = Schema::Record(&[
    defaulted(
        "amplifier",
        &INT_BOUNDS,
        Preset::Built(crate::components::any_bounds),
    ),
    defaulted(
        "duration",
        &INT_BOUNDS,
        Preset::Built(crate::components::any_bounds),
    ),
    optional("ambient", &BOOL),
    optional("visible", &BOOL),
]);
static EFFECTS_TEST: Schema = Schema::Map {
    key: &reference(MOB_EFFECTS),
    value: &EFFECT_TEST,
};
static EFFECTS_COUNT: Schema = Schema::Record(&[
    required("test", &EFFECTS_TEST),
    required("count", &INT_BOUNDS),
]);
static EFFECTS_COLLECTION: Schema = Schema::Record(&[
    optional("contains", &list(&EFFECTS_TEST)),
    optional("count", &list(&EFFECTS_COUNT)),
    optional("size", &INT_BOUNDS),
]);
static POTIONS_PREDICATE: Schema = Schema::Record(&[
    optional("potions", &holder_set(POTIONS)),
    optional("effects", &EFFECTS_COLLECTION),
]);

fn exactly(value: Value) -> Result<Value, String> {
    Ok(Value::Record(vec![value.clone(), value]))
}

fn unswapped(bounds: Value) -> Result<Value, String> {
    match (bounds.field(0), bounds.field(1)) {
        (Value::Double(min), Value::Double(max)) if min > max => Err(format!(
            "Swapped bounds in range: Optional[{}] is higher than Optional[{}]",
            calcite_java::double_to_string(*min),
            calcite_java::double_to_string(*max)
        )),
        _ => Ok(bounds),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DoubleRange {
    pub(crate) min: Option<f64>,
    pub(crate) max: Option<f64>,
}

impl DoubleRange {
    fn from_value(value: &Value) -> DoubleRange {
        let bound = |value: &Value| match value {
            Value::Double(bound) => Some(*bound),
            _ => None,
        };
        DoubleRange {
            min: bound(value.field(0)),
            max: bound(value.field(1)),
        }
    }

    pub(crate) fn matches(&self, value: f64) -> bool {
        self.min.is_none_or(|min| min <= value) && self.max.is_none_or(|max| max >= value)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Collection<P> {
    pub(crate) contains: Vec<P>,
    pub(crate) counts: Vec<(P, IntRange)>,
    pub(crate) size: Option<IntRange>,
}

impl<P> Collection<P> {
    fn from_value(value: &Value, element: impl Fn(&Value) -> P) -> Option<Collection<P>> {
        if value.is_absent() {
            return None;
        }
        let entries = |index: usize| match value.field(index) {
            Value::List(entries) => entries.as_slice(),
            _ => &[],
        };
        Some(Collection {
            contains: entries(0).iter().map(&element).collect(),
            counts: entries(1)
                .iter()
                .map(|entry| {
                    (
                        element(entry.field(0)),
                        IntRange::from_value(entry.field(1)),
                    )
                })
                .collect(),
            size: (!value.field(2).is_absent()).then(|| IntRange::from_value(value.field(2))),
        })
    }

    fn matches<V>(&self, values: &[V], test: impl Fn(&P, &V) -> bool) -> bool {
        self.contains
            .iter()
            .all(|wanted| values.iter().any(|value| test(wanted, value)))
            && self.counts.iter().all(|(wanted, range)| {
                range.matches(values.iter().filter(|value| test(wanted, value)).count() as i32)
            })
            && self
                .size
                .as_ref()
                .is_none_or(|size| size.matches(values.len() as i32))
    }
}

pub(crate) fn holds<P, V>(
    collection: &Option<Collection<P>>,
    values: &[V],
    test: impl Fn(&P, &V) -> bool,
) -> bool {
    collection
        .as_ref()
        .is_none_or(|collection| collection.matches(values, test))
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExplosionTest {
    pub(crate) shape: Option<u16>,
    pub(crate) twinkle: Option<bool>,
    pub(crate) trail: Option<bool>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModifierTest {
    pub(crate) attributes: Option<Vec<u32>>,
    pub(crate) id: Option<String>,
    pub(crate) amount: DoubleRange,
    pub(crate) operation: Option<u16>,
    pub(crate) slot: Option<u16>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EffectTest {
    pub(crate) amplifier: IntRange,
    pub(crate) duration: IntRange,
    pub(crate) ambient: Option<bool>,
    pub(crate) visible: Option<bool>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum CollectionTest {
    Items(&'static str, Option<Collection<ItemTest>>),
    Fireworks(Option<Collection<ExplosionTest>>, IntRange),
    WritableBook(Option<Collection<String>>),
    WrittenBook {
        pages: Option<Collection<Tag>>,
        author: Option<String>,
        title: Option<String>,
        generation: IntRange,
        resolved: Option<bool>,
    },
    Modifiers(Option<Collection<ModifierTest>>),
    Potions(Option<Vec<u32>>, Option<Collection<Vec<(u32, EffectTest)>>>),
}

pub(crate) fn collection_schema(kind: &str) -> Option<&'static Schema> {
    Some(match kind {
        CONTAINER | BUNDLE_CONTENTS => &ITEMS_PREDICATE,
        FIREWORKS => &FIREWORKS_PREDICATE,
        WRITABLE_BOOK => &WRITABLE_PREDICATE,
        WRITTEN_BOOK => &WRITTEN_PREDICATE,
        ATTRIBUTE_MODIFIERS => &MODIFIERS_PREDICATE,
        POTION_CONTENTS => &POTIONS_PREDICATE,
        _ => return None,
    })
}

pub(crate) fn collection_test(kind: &str, record: &Value) -> ItemTest {
    let test = match kind {
        CONTAINER | BUNDLE_CONTENTS => {
            let component = if kind == CONTAINER {
                CONTAINER
            } else {
                BUNDLE_CONTENTS
            };
            CollectionTest::Items(
                component,
                Collection::from_value(record.field(0), |test| {
                    item_predicate(test).unwrap_or(ItemTest::AllOf(Vec::new()))
                }),
            )
        }
        FIREWORKS => CollectionTest::Fireworks(
            Collection::from_value(record.field(0), explosion_test),
            IntRange::from_value(record.field(1)),
        ),
        WRITABLE_BOOK => {
            CollectionTest::WritableBook(Collection::from_value(record.field(0), text_of))
        }
        WRITTEN_BOOK => CollectionTest::WrittenBook {
            pages: Collection::from_value(record.field(0), nbt_of),
            author: optional_text(record.field(1)),
            title: optional_text(record.field(2)),
            generation: IntRange::from_value(record.field(3)),
            resolved: optional_bool(record.field(4)),
        },
        ATTRIBUTE_MODIFIERS => {
            CollectionTest::Modifiers(Collection::from_value(record.field(0), modifier_test))
        }
        POTION_CONTENTS => CollectionTest::Potions(
            optional_holders(POTIONS, record.field(0)),
            Collection::from_value(record.field(1), effects_test),
        ),
        _ => unreachable!("{kind} is a component predicate type"),
    };
    ItemTest::Collection(Box::new(test))
}

pub(crate) fn text_of(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        _ => String::new(),
    }
}

fn optional_text(value: &Value) -> Option<String> {
    (!value.is_absent()).then(|| text_of(value))
}

pub(crate) fn nbt_of(value: &Value) -> Tag {
    match value {
        Value::Nbt(tag) => crate::text::canonical(tag),
        _ => Tag::String(String::new()),
    }
}

fn enum_of(value: &Value) -> Option<u16> {
    match value {
        Value::Enum(index) => Some(*index),
        _ => None,
    }
}

fn explosion_test(value: &Value) -> ExplosionTest {
    ExplosionTest {
        shape: enum_of(value.field(0)),
        twinkle: optional_bool(value.field(1)),
        trail: optional_bool(value.field(2)),
    }
}

fn modifier_test(value: &Value) -> ModifierTest {
    ModifierTest {
        attributes: optional_holders(ATTRIBUTES, value.field(0)),
        id: optional_text(value.field(1)),
        amount: DoubleRange::from_value(value.field(2)),
        operation: enum_of(value.field(3)),
        slot: enum_of(value.field(4)),
    }
}

fn effects_test(value: &Value) -> Vec<(u32, EffectTest)> {
    let Value::Map(entries) = value else {
        return Vec::new();
    };
    entries
        .iter()
        .filter_map(|(effect, test)| match effect {
            Value::Reference(effect) => Some((
                *effect,
                EffectTest {
                    amplifier: IntRange::from_value(test.field(0)),
                    duration: IntRange::from_value(test.field(1)),
                    ambient: optional_bool(test.field(2)),
                    visible: optional_bool(test.field(3)),
                },
            )),
            _ => None,
        })
        .collect()
}
