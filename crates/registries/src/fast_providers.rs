use std::sync::OnceLock;

use calcite_data::entry_id;
use calcite_random::IntProvider;

use crate::codecs::enchantment_providers::{BY_COST, BY_COST_WITH_DIFFICULTY};
use crate::codecs::int_providers::int_provider;
use crate::install::elements;
use crate::value::Value;

const PROVIDERS: &str = "minecraft:enchantment_provider";
const ENCHANTMENTS: &str = "minecraft:enchantment";

pub enum EnchantmentSet {
    Tag(String),
    Direct(Vec<u32>),
}

pub enum EnchantmentProvider {
    Single {
        enchantment: Option<u32>,
        level: IntProvider,
    },
    ByCost {
        enchantments: EnchantmentSet,
        cost: IntProvider,
    },
    ByCostWithDifficulty {
        enchantments: EnchantmentSet,
        min_cost: i32,
        max_cost_span: i32,
    },
}

static BUILT: OnceLock<Vec<(&'static str, EnchantmentProvider)>> = OnceLock::new();

fn set(value: &Value) -> EnchantmentSet {
    match value {
        Value::TagSet(tag) => EnchantmentSet::Tag(tag.clone()),
        other => EnchantmentSet::Direct(
            other
                .items()
                .iter()
                .filter_map(|entry| entry_id(ENCHANTMENTS, entry.text()))
                .collect(),
        ),
    }
}

fn provider(value: &Value) -> EnchantmentProvider {
    let (kind, body) = value.case();
    match kind {
        BY_COST => EnchantmentProvider::ByCost {
            enchantments: set(body.at(0)),
            cost: int_provider(body.at(1)),
        },
        BY_COST_WITH_DIFFICULTY => EnchantmentProvider::ByCostWithDifficulty {
            enchantments: set(body.at(0)),
            min_cost: body.at(1).int(),
            max_cost_span: body.at(2).int(),
        },
        _ => EnchantmentProvider::Single {
            enchantment: entry_id(ENCHANTMENTS, body.at(0).text()),
            level: int_provider(body.at(1)),
        },
    }
}

pub fn enchantment_provider(name: &str) -> Option<&'static EnchantmentProvider> {
    let built = BUILT.get_or_init(|| {
        elements(PROVIDERS)
            .iter()
            .map(|(id, value)| (id.as_str(), provider(value)))
            .collect()
    });
    built
        .iter()
        .find(|(id, _)| *id == name)
        .map(|(_, provider)| provider)
}
