use calcite_codec::json::{self, Members};
use calcite_codec::{DataResult, Fields};
use calcite_data::DoubleBounds;
use calcite_java::json::JsonElement;
use calcite_loot::decode::LootDecoder;
use calcite_loot::decode::holders::owned_slice;

use super::parts::{condition, doubles};
use crate::definition::{HurtCriterion, KillCriterion};

pub fn kill<'a>(
    fields: &mut Fields<'a>,
    members: &'a Members,
    decoder: &LootDecoder,
) -> Option<KillCriterion> {
    let entity = condition(fields, members, "entity", decoder);
    let killing_blow = fields.take(json::optional_field(members, "killing_blow", |input| {
        decoder.damage_source(input)
    }));
    Some(KillCriterion {
        entity: owned_slice(entity?.into_iter().collect()),
        killing_blow: killing_blow?,
    })
}

pub fn any_hurt() -> HurtCriterion {
    HurtCriterion {
        dealt: DoubleBounds::ANY,
        taken: DoubleBounds::ANY,
        source_entity: None,
        blocked: None,
        kind: None,
    }
}

pub fn hurt<'a>(input: &'a JsonElement, decoder: &LootDecoder) -> DataResult<'a, HurtCriterion> {
    json::map(input).flat_map(|members| {
        let mut fields = Fields::new();
        let dealt = fields.take(doubles(members, "dealt"));
        let taken = fields.take(doubles(members, "taken"));
        let source_entity = fields.take(json::optional_field(members, "source_entity", |input| {
            decoder.entity_predicate(input)
        }));
        let blocked = fields.take(json::optional_field(members, "blocked", json::boolean));
        let kind = fields.take(json::optional_field(members, "type", |input| {
            decoder.damage_source(input)
        }));
        fields.finish(|| {
            Some(HurtCriterion {
                dealt: dealt?,
                taken: taken?,
                source_entity: source_entity?,
                blocked: blocked?,
                kind: kind?,
            })
        })
    })
}
