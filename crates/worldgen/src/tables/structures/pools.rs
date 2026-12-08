use calcite_nbt::Tag;
use calcite_registries::codecs::features::PLACED_FEATURE_DIRECT;
use calcite_registries::codecs::pools::POOL_ELEMENT;
use calcite_registries::codecs::processors::PROCESSOR_LIST_DIRECT;
use calcite_registries::schema::Schema;
use calcite_registries::value::Value;
use calcite_registries::{decode_installed_partial, encode};

use super::Structures;
use crate::names::{NameId, intern};
use crate::structure_defs::{AliasDef, ElementDef, PoolDef, PoolId, Projection};
use crate::tables::features::{Features, inline_converted};
use crate::tables::leak;
use crate::template::template_id;

fn projection(value: &Value) -> Projection {
    match value.text() {
        "rigid" => Projection::Rigid,
        _ => Projection::TerrainMatching,
    }
}

fn holder_tag(value: &Value, schema: &'static Schema) -> &'static Tag {
    leak::value(match value {
        Value::Inline(direct) => encode(schema, direct),
        named => Tag::String(named.text().to_owned()),
    })
}

pub(super) fn waterlogging(value: &Value) -> bool {
    value.text() == "apply_waterlogging"
}

impl Structures<'_, '_, '_> {
    pub(super) fn named_pool(&mut self, id: &str, value: &Value) -> PoolId {
        let name = intern(id);
        let pool = self.pool_body(value);
        self.pools.push(pool);
        self.pool_index.insert(name, self.pools.len() - 1);
        name
    }

    pub(super) fn pool(&mut self, value: &Value) -> PoolId {
        match value {
            Value::Inline(direct) => {
                let name = format!(" inline pool {}", self.pools.len());
                self.named_pool(&name, direct)
            }
            named => intern(named.text()),
        }
    }

    fn pool_body(&mut self, value: &Value) -> PoolDef {
        let fallback = self.pool(value.at(0));
        let mut elements = Vec::new();
        let mut templates = Vec::new();
        for (index, entry) in value.at(1).items().iter().enumerate() {
            elements.push(element(self.features, entry.at(0)));
            templates.extend(std::iter::repeat_n(
                index as u16,
                entry.at(1).int() as usize,
            ));
        }
        PoolDef {
            fallback,
            elements: leak::slice(elements),
            templates: leak::slice(templates),
        }
    }

    pub(super) fn aliases(&self, value: &Value) -> &'static [AliasDef] {
        leak::slice(value.items().iter().map(alias).collect())
    }
}

pub fn element(features: &mut Features, value: &Value) -> ElementDef {
    projected_element(features, value, None)
}

fn projected_element(
    features: &mut Features,
    value: &Value,
    forced: Option<Projection>,
) -> ElementDef {
    let (kind, body) = value.case();
    let projected = |own: &Value| forced.unwrap_or_else(|| projection(own));
    match kind {
        0 => ElementDef::Empty,
        1 => ElementDef::Feature {
            feature: features.placed(body.at(0)),
            feature_tag: holder_tag(body.at(0), &PLACED_FEATURE_DIRECT),
            projection: projected(body.at(1)),
        },
        3 => {
            let projection = projected(body.at(1));
            let elements = body
                .at(0)
                .items()
                .iter()
                .map(|inner| projected_element(features, inner, Some(projection)))
                .collect();
            ElementDef::List {
                elements: leak::slice(elements),
                projection,
            }
        }
        _ => ElementDef::Single {
            template: template_id(body.at(0).text()),
            legacy: kind == 2,
            processors: features.processor_list(body.at(1)),
            processors_tag: holder_tag(body.at(1), &PROCESSOR_LIST_DIRECT),
            projection: projected(body.at(2)),
            override_waterlogging: body.field(3).map(waterlogging),
        },
    }
}

pub fn saved_element(tag: &Tag) -> (Option<&'static ElementDef>, Option<String>) {
    let (value, error) = decode_installed_partial(&POOL_ELEMENT, tag);
    (
        value
            .and_then(|value| inline_converted(|features| element(features, &value)))
            .map(leak::value),
        error,
    )
}

fn pool_key(value: &Value) -> NameId {
    intern(value.text())
}

fn alias(value: &Value) -> AliasDef {
    let (kind, body) = value.case();
    match kind {
        0 => AliasDef::Direct {
            alias: pool_key(body.at(0)),
            target: pool_key(body.at(1)),
        },
        1 => AliasDef::Random {
            alias: pool_key(body.at(0)),
            targets: leak::slice(
                body.at(1)
                    .items()
                    .iter()
                    .map(|entry| (pool_key(entry.at(0)), entry.at(1).int()))
                    .collect(),
            ),
        },
        _ => AliasDef::RandomGroup {
            groups: leak::slice(
                body.at(0)
                    .items()
                    .iter()
                    .map(|entry| {
                        (
                            leak::slice(entry.at(0).items().iter().map(alias).collect())
                                as &'static [AliasDef],
                            entry.at(1).int(),
                        )
                    })
                    .collect(),
            ),
        },
    }
}
