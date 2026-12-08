use calcite_codec::DataResult;
use calcite_nbt::{Compound, Tag};

use crate::components::shared::{LENIENT_COMPOUND, holder_set};
use crate::components::{INT_BOUNDS, PREDICATE_TYPES, any_bounds, kind_of};
use crate::decode::{Context, decode};
use crate::registries::{name_of, tag_entries};
use crate::schema::{Bounds, EnumWire, ListShape, Preset, Schema, defaulted, optional};
use crate::stack::ItemStack;
use crate::value::Value;

const ENCHANTMENTS: &str = "minecraft:enchantment";
const ITEMS: &str = "minecraft:item";
const DAMAGE: &str = "minecraft:damage";
const ENCHANTMENTS_PREDICATE: &str = "minecraft:enchantments";
const STORED_ENCHANTMENTS: &str = "minecraft:stored_enchantments";
const CUSTOM_DATA: &str = "minecraft:custom_data";
const JUKEBOX_PLAYABLE: &str = "minecraft:jukebox_playable";
const TRIM: &str = "minecraft:trim";
const FIREWORK_EXPLOSION: &str = "minecraft:firework_explosion";
const VILLAGER_VARIANT: &str = "minecraft:villager/variant";
const JUKEBOX_SONGS: &str = "minecraft:jukebox_song";
const TRIM_MATERIALS: &str = "minecraft:trim_material";
const TRIM_PATTERNS: &str = "minecraft:trim_pattern";
const VILLAGER_TYPES: &str = "minecraft:villager_type";

static JUKEBOX_PREDICATE: Schema = Schema::Record(&[optional("song", &holder_set(JUKEBOX_SONGS))]);
static TRIM_PREDICATE: Schema = Schema::Record(&[
    optional("material", &holder_set(TRIM_MATERIALS)),
    optional("pattern", &holder_set(TRIM_PATTERNS)),
]);
static FIREWORK_SHAPES: Schema = Schema::Enum(
    &[
        ("small_ball", 0),
        ("large_ball", 1),
        ("star", 2),
        ("creeper", 3),
        ("burst", 4),
    ],
    EnumWire::Zero,
);
static FIREWORK_EXPLOSION_PREDICATE: Schema = Schema::Record(&[
    optional("shape", &FIREWORK_SHAPES),
    optional("has_twinkle", &crate::components::shared::BOOL),
    optional("has_trail", &crate::components::shared::BOOL),
]);
static VILLAGER_TYPE_PREDICATE: Schema = holder_set(VILLAGER_TYPES);

static DAMAGE_PREDICATE: Schema = Schema::Record(&[
    defaulted("durability", &INT_BOUNDS, Preset::Built(any_bounds)),
    defaulted("damage", &INT_BOUNDS, Preset::Built(any_bounds)),
]);
static ENCHANTMENT_PREDICATE: Schema = Schema::Record(&[
    optional("enchantments", &holder_set(ENCHANTMENTS)),
    defaulted("levels", &INT_BOUNDS, Preset::Built(any_bounds)),
]);
static ENCHANTMENT_PREDICATES: Schema = Schema::List(ListShape {
    element: &ENCHANTMENT_PREDICATE,
    min: 0,
    max: usize::MAX,
    bounds: Bounds::Range,
    distinct: false,
    counted: false,
});

#[derive(Debug, Clone, PartialEq)]
pub struct IntRange {
    min: Option<i32>,
    max: Option<i32>,
}

impl IntRange {
    pub(crate) fn from_value(value: &Value) -> IntRange {
        let bound = |value: &Value| match value {
            Value::Int(bound) => Some(*bound),
            _ => None,
        };
        IntRange {
            min: bound(value.field(0)),
            max: bound(value.field(1)),
        }
    }

    pub(crate) fn matches(&self, value: i32) -> bool {
        self.min.is_none_or(|min| min <= value) && self.max.is_none_or(|max| max >= value)
    }

    fn is_any(&self) -> bool {
        self.min.is_none() && self.max.is_none()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EnchantmentTest {
    enchantments: Option<Vec<u32>>,
    levels: IntRange,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ItemTest {
    Item(u32),
    Tag(Vec<u32>),
    Equals(u16, Value),
    Has(u16),
    Count(IntRange),
    Damage(IntRange, IntRange),
    Enchantments(u16, Vec<EnchantmentTest>),
    CustomData(Compound),
    Collection(Box<crate::collections::CollectionTest>),
    Jukebox(Option<Vec<u32>>),
    Trim(Option<Vec<u32>>, Option<Vec<u32>>),
    FireworkExplosion {
        shape: Option<u16>,
        twinkle: Option<bool>,
        trail: Option<bool>,
    },
    VillagerType(Vec<u32>),
    Not(Box<ItemTest>),
    AnyOf(Vec<ItemTest>),
    AllOf(Vec<ItemTest>),
}

pub fn item_predicate(value: &Value) -> Option<ItemTest> {
    let mut tests = Vec::new();
    if !value.field(0).is_absent() {
        tests.push(ItemTest::Tag(holders(ITEMS, value.field(0))));
    }
    tests.push(ItemTest::Count(IntRange::from_value(value.field(1))));
    if let Value::Patch(exact) = value.field(2) {
        tests.extend(
            exact
                .0
                .iter()
                .filter_map(|(id, expected)| Some(ItemTest::Equals(*id, expected.clone()?))),
        );
    }
    if let Value::Map(predicates) = value.field(3) {
        for (kind, data) in predicates {
            tests.push(sub_predicate(kind, data)?);
        }
    }
    Some(ItemTest::AllOf(tests))
}

fn sub_predicate(kind: &Value, data: &Value) -> Option<ItemTest> {
    let (side, id) = kind_of(kind);
    if side == 1 {
        return Some(ItemTest::Has(id as u16));
    }
    Some(predicate_test(name_of(PREDICATE_TYPES, id), data))
}

pub fn decode_count<'a>(context: &dyn Context, tag: &'a Tag) -> DataResult<'a, ItemTest> {
    decode(context, &INT_BOUNDS, tag).map(|bounds| ItemTest::Count(IntRange::from_value(&bounds)))
}

pub fn decode_predicate<'a>(
    context: &dyn Context,
    kind: &str,
    tag: &'a Tag,
) -> Option<DataResult<'a, ItemTest>> {
    let schema = predicate_schema(kind)?;
    Some(decode(context, schema, tag).map(|value| predicate_test(kind, &value)))
}

pub(crate) fn predicate_schema(kind: &str) -> Option<&'static Schema> {
    Some(match kind {
        DAMAGE => &DAMAGE_PREDICATE,
        ENCHANTMENTS_PREDICATE | STORED_ENCHANTMENTS => &ENCHANTMENT_PREDICATES,
        CUSTOM_DATA => &LENIENT_COMPOUND,
        JUKEBOX_PLAYABLE => &JUKEBOX_PREDICATE,
        TRIM => &TRIM_PREDICATE,
        FIREWORK_EXPLOSION => &FIREWORK_EXPLOSION_PREDICATE,
        VILLAGER_VARIANT => &VILLAGER_TYPE_PREDICATE,
        _ => return crate::collections::collection_schema(kind),
    })
}

pub(crate) fn predicate_test(kind: &str, value: &Value) -> ItemTest {
    match kind {
        DAMAGE => ItemTest::Damage(
            IntRange::from_value(value.field(0)),
            IntRange::from_value(value.field(1)),
        ),
        ENCHANTMENTS_PREDICATE | STORED_ENCHANTMENTS => {
            let component =
                crate::components::id_of(kind).expect("both predicates name a component");
            ItemTest::Enchantments(component, enchantment_tests(value))
        }
        CUSTOM_DATA => match value {
            Value::Nbt(Tag::Compound(compound)) => ItemTest::CustomData(compound.clone()),
            _ => unreachable!("a lenient compound decodes to a compound"),
        },
        JUKEBOX_PLAYABLE => ItemTest::Jukebox(optional_holders(JUKEBOX_SONGS, value.field(0))),
        TRIM => ItemTest::Trim(
            optional_holders(TRIM_MATERIALS, value.field(0)),
            optional_holders(TRIM_PATTERNS, value.field(1)),
        ),
        FIREWORK_EXPLOSION => ItemTest::FireworkExplosion {
            shape: match value.field(0) {
                Value::Enum(shape) => Some(*shape),
                _ => None,
            },
            twinkle: optional_bool(value.field(1)),
            trail: optional_bool(value.field(2)),
        },
        VILLAGER_VARIANT => ItemTest::VillagerType(holders(VILLAGER_TYPES, value)),
        _ => crate::collections::collection_test(kind, value),
    }
}

pub(crate) fn optional_holders(registry: &str, set: &Value) -> Option<Vec<u32>> {
    (!set.is_absent()).then(|| holders(registry, set))
}

pub(crate) fn optional_bool(value: &Value) -> Option<bool> {
    match value {
        Value::Bool(value) => Some(*value),
        _ => None,
    }
}

fn reference_in(set: &Option<Vec<u32>>, value: &Value) -> bool {
    match set {
        None => true,
        Some(set) => matches!(value, Value::Reference(id) if set.contains(id)),
    }
}

fn component_matches(stack: &ItemStack, name: &str, test: impl Fn(&Value) -> bool) -> bool {
    let id = crate::components::id_of(name).expect("vanilla has this component");
    stack.get(id).is_some_and(test)
}

fn enchantment_tests(tests: &Value) -> Vec<EnchantmentTest> {
    let Value::List(tests) = tests else {
        unreachable!("enchantment predicates are a list");
    };
    tests
        .iter()
        .map(|test| EnchantmentTest {
            enchantments: match test.field(0) {
                Value::Absent => None,
                set => Some(holders(ENCHANTMENTS, set)),
            },
            levels: IntRange::from_value(test.field(1)),
        })
        .collect()
}

fn holders(registry: &str, set: &Value) -> Vec<u32> {
    match set {
        Value::Named(tag) => tag_entries(registry, tag).unwrap_or_default(),
        Value::List(entries) => entries
            .iter()
            .filter_map(|entry| match entry {
                Value::Reference(id) => Some(*id),
                _ => None,
            })
            .collect(),
        _ => unreachable!("a holder set is a tag or a list"),
    }
}

impl ItemTest {
    pub fn matches(&self, stack: &ItemStack) -> bool {
        match self {
            ItemTest::Item(item) => stack.item == *item,
            ItemTest::Tag(items) => items.contains(&stack.item),
            ItemTest::Equals(component, expected) => {
                stack.has_exact_component(*component, expected)
            }
            ItemTest::Has(component) => stack.get(*component).is_some(),
            ItemTest::Count(range) => range.matches(stack.count),
            ItemTest::Damage(durability, damage) => {
                let Some(taken) = stack.damage_component() else {
                    return false;
                };
                durability.matches(stack.max_damage_or_zero().wrapping_sub(taken))
                    && damage.matches(taken)
            }
            ItemTest::Enchantments(component, tests) => match stack.get(*component) {
                Some(Value::Map(applied)) => tests.iter().all(|test| test.contained_in(applied)),
                _ => false,
            },
            ItemTest::CustomData(expected) => {
                let empty = Tag::Compound(Compound::new());
                calcite_nbt::tags_match(
                    &Tag::Compound(expected.clone()),
                    stack.custom_data().unwrap_or(&empty),
                )
            }
            ItemTest::Collection(test) => test.matches(stack),
            ItemTest::Jukebox(songs) => {
                component_matches(stack, JUKEBOX_PLAYABLE, |song| reference_in(songs, song))
            }
            ItemTest::Trim(materials, patterns) => component_matches(stack, TRIM, |trim| {
                reference_in(materials, trim.field(0)) && reference_in(patterns, trim.field(1))
            }),
            ItemTest::FireworkExplosion {
                shape,
                twinkle,
                trail,
            } => component_matches(stack, FIREWORK_EXPLOSION, |explosion| {
                shape.is_none_or(|shape| *explosion.field(0) == Value::Enum(shape))
                    && twinkle.is_none_or(|twinkle| *explosion.field(4) == Value::Bool(twinkle))
                    && trail.is_none_or(|trail| *explosion.field(3) == Value::Bool(trail))
            }),
            ItemTest::VillagerType(types) => component_matches(
                stack,
                VILLAGER_VARIANT,
                |kind| matches!(kind, Value::Reference(id) if types.contains(id)),
            ),
            ItemTest::Not(test) => !test.matches(stack),
            ItemTest::AnyOf(tests) => tests.iter().any(|test| test.matches(stack)),
            ItemTest::AllOf(tests) => tests.iter().all(|test| test.matches(stack)),
        }
    }
}

impl EnchantmentTest {
    fn contained_in(&self, applied: &[(Value, Value)]) -> bool {
        let level_of = |enchantment: u32| {
            applied
                .iter()
                .find(|(key, _)| *key == Value::Reference(enchantment))
                .map_or(0, |(_, level)| match level {
                    Value::Int(level) => *level,
                    _ => 0,
                })
        };
        match &self.enchantments {
            Some(enchantments) => enchantments.iter().any(|&enchantment| {
                let level = level_of(enchantment);
                level != 0 && self.levels.matches(level)
            }),
            None if !self.levels.is_any() => applied.iter().any(|(_, level)| match level {
                Value::Int(level) => self.levels.matches(*level),
                _ => false,
            }),
            None => !applied.is_empty(),
        }
    }
}
