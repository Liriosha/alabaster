use std::collections::HashMap;

use calcite_registries::value::Value;

use crate::feature::defs::{ProviderDef, ProviderNoise, StateId};
use crate::tables::features::blocks::{blocks_in_order, direction, predicate, state_id, states};
use crate::tables::leak;
use crate::tables::noises::noise_def;
use crate::tables::values::{int_def, weighted};

const PROVIDERS: &str = "minecraft:worldgen/block_state_provider";

pub struct Providers<'r> {
    named: HashMap<&'r str, &'r Value>,
}

impl<'r> Providers<'r> {
    pub fn new(registry: &'r calcite_registries::LoadedRegistry) -> Providers<'r> {
        Providers {
            named: registry
                .entries
                .iter()
                .map(|entry| (entry.id.as_str(), &entry.value))
                .collect(),
        }
    }

    pub fn installed() -> Providers<'static> {
        Providers {
            named: calcite_registries::elements(PROVIDERS)
                .iter()
                .map(|(id, value)| (id.as_str(), value))
                .collect(),
        }
    }

    pub fn provider(&self, value: &Value) -> ProviderDef {
        match value {
            Value::Reference(id) => self.direct(
                self.named
                    .get(id.as_str())
                    .unwrap_or_else(|| panic!("the block state provider {id} is bound")),
            ),
            Value::Inline(direct) => self.direct(direct),
            other => panic!("a block state provider is a reference or inline, not {other:?}"),
        }
    }

    fn direct(&self, value: &Value) -> ProviderDef {
        match value {
            Value::First(full) => ProviderDef::Simple(state_id(full)),
            Value::Second(typed) => self.typed(typed),
            other => panic!("a direct block state provider is a state or typed, not {other:?}"),
        }
    }

    fn typed(&self, value: &Value) -> ProviderDef {
        let (kind, body) = value.case();
        let nested = |value: &Value| -> &'static ProviderDef { leak::value(self.provider(value)) };
        match kind {
            0 => ProviderDef::CopyProperties(nested(body.at(0))),
            1 => {
                let variety = body.at(0).items();
                ProviderDef::DualNoise {
                    noise: noise(body.at(3), body.at(4)),
                    scale: body.at(5).float(),
                    states: states(body.at(6)),
                    variety: [variety[0].int(), variety[1].int()],
                    slow_noise: noise(body.at(3), body.at(1)),
                    slow_scale: body.at(2).float(),
                }
            }
            2 => ProviderDef::Noise {
                noise: noise(body.at(0), body.at(1)),
                scale: body.at(2).float(),
                states: states(body.at(3)),
            },
            3 => ProviderDef::NoiseThreshold {
                noise: noise(body.at(0), body.at(1)),
                scale: body.at(2).float(),
                threshold: body.at(3).float(),
                high_chance: body.at(4).float(),
                default: state_id(body.at(5)),
                low: states(body.at(6)),
                high: states(body.at(7)),
            },
            4 => ProviderDef::RandomBlock(blocks_in_order(body.at(0))),
            5 => ProviderDef::RandomizedInt {
                source: nested(body.at(0)),
                property: leak::text(body.at(1).text()),
                values: int_def(body.at(2)),
            },
            6 => ProviderDef::Rotated {
                state: nested(body.at(0)),
                direction: body.field(1).map(direction),
            },
            7 => ProviderDef::RuleBased {
                fallback: body.field(0).map(nested),
                rules: leak::slice(
                    body.at(1)
                        .items()
                        .iter()
                        .map(|rule| (predicate(rule.at(0)), self.provider(rule.at(1))))
                        .collect(),
                ),
            },
            8 => ProviderDef::Simple(state_id(body.at(0))),
            _ => ProviderDef::Weighted(weighted::<StateId>(body.at(0), state_id)),
        }
    }
}

fn noise(seed: &Value, parameters: &Value) -> &'static ProviderNoise {
    leak::value(ProviderNoise::new(seed.long(), noise_def("", parameters)))
}
