use calcite_codec::{DataResult, json};
use calcite_java::json::JsonElement;
use calcite_nbt::{Compound, Tag};

use crate::decode::{Decoding, decode};
use crate::encode::encode;
use crate::references::{identifier, unported};
use crate::schema::{Case, Custom};
use crate::value::Value;

const ROOT: &str = "minecraft:root";

pub struct Keyed {
    pub registry: &'static str,
    pub cases: &'static [Case],
}

impl Keyed {
    fn case<'a>(&self, key: &str) -> DataResult<'a, &'static Case> {
        let registry = self.registry;
        let cases = self.cases;
        identifier(&JsonElement::String(key.to_owned()))
            .detach()
            .flat_map(move |id| match cases.iter().find(|case| case.name == id) {
                Some(case) => DataResult::Success(case),
                None if calcite_data::registry(registry)
                    .and_then(|known| known.id_of(&id))
                    .is_some() =>
                {
                    unported(registry, &id)
                }
                None => DataResult::error(move || {
                    format!("Unknown registry key in ResourceKey[{ROOT} / {registry}]: {id}")
                }),
            })
    }

    fn named(&self, name: &str) -> &'static Case {
        self.cases
            .iter()
            .find(|case| case.name == name)
            .expect("decoded keys name a case")
    }
}

impl Custom for Keyed {
    fn decode<'a>(&self, decoding: &Decoding, input: &'a JsonElement) -> DataResult<'a, Value> {
        json::dispatched_map(
            input,
            |key| self.case(key),
            |case, element| decode(decoding, case.body, element),
        )
        .map(|entries| {
            Value::Map(
                entries
                    .into_iter()
                    .map(|(case, value)| (Value::String(case.name.to_owned()), value))
                    .collect(),
            )
        })
    }

    fn encode(&self, value: &Value) -> Tag {
        let Value::Map(entries) = value else {
            panic!("a keyed map decodes to a map");
        };
        let mut compound = Compound::new();
        for (name, part) in entries {
            compound.insert(
                name.text().to_owned(),
                encode(self.named(name.text()).body, part),
            );
        }
        Tag::Compound(compound)
    }
}
