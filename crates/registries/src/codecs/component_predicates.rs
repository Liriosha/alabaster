use calcite_codec::{DataResult, json};
use calcite_java::json::JsonElement;
use calcite_nbt::{Compound, Tag};

use super::bounds::{DOUBLE_BOUNDS, INT_BOUNDS};
use super::components::NBT_PREDICATE;
use super::enchantment::SLOT_GROUPS;
use super::enchantment_effects::OPERATIONS;
use super::predicates::{EFFECTS, ITEM};
use crate::decode::{Decoding, decode};
use crate::encode::encode;
use crate::references::identifier;
use crate::schema::{
    Case, Custom, Field, Preset, Schema, case, defaulted, list, optional, required,
};
use crate::value::Value;

const ROOT: &str = "minecraft:root";
const PREDICATE_TYPES: &str = "minecraft:data_component_predicate_type";
const COMPONENT_TYPES: &str = "minecraft:data_component_type";
const ANY: Preset = Preset::Built(|| Value::Record(vec![None, None]));

const fn ints(name: &'static str) -> Field {
    defaulted(name, &INT_BOUNDS, ANY)
}

macro_rules! collection {
    ($name:ident, $element:expr) => {
        static $name: Schema = Schema::Record(&[
            optional("contains", &list($element)),
            optional(
                "count",
                &list(&Schema::Record(&[
                    required("test", $element),
                    required("count", &INT_BOUNDS),
                ])),
            ),
            optional("size", &INT_BOUNDS),
        ]);
    };
}

static DAMAGE: Schema = Schema::Record(&[ints("durability"), ints("damage")]);
static ENCHANTMENT: Schema = Schema::Record(&[
    optional("enchantments", &Schema::HolderSet("minecraft:enchantment")),
    ints("levels"),
]);
static ENCHANTMENTS: Schema = list(&ENCHANTMENT);
collection!(EFFECT_COLLECTION, &EFFECTS);
static POTIONS: Schema = Schema::Record(&[
    optional("potions", &Schema::HolderSet("minecraft:potion")),
    optional("effects", &EFFECT_COLLECTION),
]);
collection!(ITEM_COLLECTION, &ITEM);
static ITEMS: Schema = Schema::Record(&[optional("items", &ITEM_COLLECTION)]);
static SHAPES: Schema = Schema::Enum(&["small_ball", "large_ball", "star", "creeper", "burst"]);
static EXPLOSION: Schema = Schema::Record(&[
    optional("shape", &SHAPES),
    optional("has_twinkle", &Schema::Bool),
    optional("has_trail", &Schema::Bool),
]);
collection!(EXPLOSION_COLLECTION, &EXPLOSION);
static FIREWORKS: Schema = Schema::Record(&[
    optional("explosions", &EXPLOSION_COLLECTION),
    ints("flight_duration"),
]);
collection!(PAGE_COLLECTION, &Schema::String);
static WRITABLE_BOOK: Schema = Schema::Record(&[optional("pages", &PAGE_COLLECTION)]);
collection!(TEXT_COLLECTION, &Schema::Text);
static WRITTEN_BOOK: Schema = Schema::Record(&[
    optional("pages", &TEXT_COLLECTION),
    optional("author", &Schema::String),
    optional("title", &Schema::String),
    ints("generation"),
    optional("resolved", &Schema::Bool),
]);
static MODIFIER: Schema = Schema::Record(&[
    optional("attribute", &Schema::HolderSet("minecraft:attribute")),
    optional("id", &Schema::Identifier),
    defaulted("amount", &DOUBLE_BOUNDS, ANY),
    optional("operation", &OPERATIONS),
    optional("slot", &SLOT_GROUPS),
]);
collection!(MODIFIER_COLLECTION, &MODIFIER);
static MODIFIERS: Schema = Schema::Record(&[optional("modifiers", &MODIFIER_COLLECTION)]);
static TRIM: Schema = Schema::Record(&[
    optional("material", &Schema::HolderSet("minecraft:trim_material")),
    optional("pattern", &Schema::HolderSet("minecraft:trim_pattern")),
]);
static JUKEBOX: Schema = Schema::Record(&[optional(
    "song",
    &Schema::HolderSet("minecraft:jukebox_song"),
)]);

static PREDICATES: [Case; 15] = [
    case("minecraft:damage", &DAMAGE),
    case("minecraft:enchantments", &ENCHANTMENTS),
    case("minecraft:stored_enchantments", &ENCHANTMENTS),
    case("minecraft:potion_contents", &POTIONS),
    case("minecraft:custom_data", &NBT_PREDICATE),
    case("minecraft:container", &ITEMS),
    case("minecraft:bundle_contents", &ITEMS),
    case("minecraft:firework_explosion", &EXPLOSION),
    case("minecraft:fireworks", &FIREWORKS),
    case("minecraft:writable_book_content", &WRITABLE_BOOK),
    case("minecraft:written_book_content", &WRITTEN_BOOK),
    case("minecraft:attribute_modifiers", &MODIFIERS),
    case("minecraft:trim", &TRIM),
    case("minecraft:jukebox_playable", &JUKEBOX),
    case(
        "minecraft:villager/variant",
        &Schema::HolderSet("minecraft:villager_type"),
    ),
];

pub struct PartialComponents;

pub static PARTIAL_COMPONENTS: Schema = Schema::Custom(&PartialComponents);

fn kind<'a>(key: &str) -> DataResult<'a, (String, &'static Schema)> {
    match identifier(&JsonElement::String(key.to_owned())).detach() {
        DataResult::Success(id) => {
            if let Some(found) = PREDICATES.iter().find(|case| case.name == id) {
                return DataResult::Success((id, found.body));
            }
            if calcite_items::component_id(&id).is_some() {
                return DataResult::Success((id, &Schema::Unit));
            }
            DataResult::error(move || {
                format!(
                    "Failed to parse either. First: Unknown registry key in ResourceKey[{ROOT} / {PREDICATE_TYPES}]: {id}; Second: Unknown registry key in ResourceKey[{ROOT} / {COMPONENT_TYPES}]: {id}"
                )
            })
        }
        DataResult::Error(message, _) => {
            let text = message.render();
            DataResult::error(move || {
                format!("Failed to parse either. First: {text}; Second: {text}")
            })
        }
    }
}

impl Custom for PartialComponents {
    fn decode<'a>(&self, decoding: &Decoding, input: &'a JsonElement) -> DataResult<'a, Value> {
        json::dispatched_map(input, kind, |(_, schema), element| {
            decode(decoding, schema, element)
        })
        .map(|entries| {
            Value::Map(
                entries
                    .into_iter()
                    .map(|((name, _), value)| (Value::String(name), value))
                    .collect(),
            )
        })
    }

    fn encode(&self, value: &Value) -> Tag {
        let Value::Map(entries) = value else {
            panic!("component predicates decode to a map");
        };
        let mut compound = Compound::new();
        for (name, part) in entries {
            let schema = PREDICATES
                .iter()
                .find(|case| case.name == name.text())
                .map_or(&Schema::Unit, |case| case.body);
            compound.insert(name.text().to_owned(), encode(schema, part));
        }
        Tag::Compound(compound)
    }
}
