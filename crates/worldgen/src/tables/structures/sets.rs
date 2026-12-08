use calcite_registries::value::Value;

use super::Structures;
use crate::structure_defs::{
    ExclusionDef, PlacementDef, PlacementKind, ReductionMethod, SelectionDef, StructureSetDef,
};
use crate::tables::leak;

fn reduction(value: &Value) -> ReductionMethod {
    match value.text() {
        "legacy_type_1" => ReductionMethod::LegacyType1,
        "legacy_type_2" => ReductionMethod::LegacyType2,
        "legacy_type_3" => ReductionMethod::LegacyType3,
        _ => ReductionMethod::Default,
    }
}

fn offset(value: &Value) -> [i32; 3] {
    let parts = value.items();
    [parts[0].int(), parts[1].int(), parts[2].int()]
}

impl Structures<'_, '_, '_> {
    pub(super) fn set(&mut self, id: &str, value: &Value) -> StructureSetDef {
        let entries = value
            .at(0)
            .items()
            .iter()
            .map(|entry| SelectionDef {
                structure: self.structure_ref(entry.at(0)),
                weight: entry.at(1).int(),
            })
            .collect();
        StructureSetDef {
            name: leak::text(id),
            placement: self.placement(value.at(1)),
            entries: leak::slice(entries),
        }
    }

    fn structure_ref(&mut self, value: &Value) -> u16 {
        match value {
            Value::Inline(direct) => {
                let structure = self.structure(" inline structure", direct);
                self.structures.push(structure);
                (self.structures.len() - 1) as u16
            }
            named => *self
                .structure_ids
                .get(named.text())
                .unwrap_or_else(|| panic!("the structure {} is bound", named.text())),
        }
    }

    fn placement(&self, value: &Value) -> PlacementDef {
        let (kind, body) = value.case();
        if kind == 1 {
            return PlacementDef {
                locate_offset: [0; 3],
                reduction: ReductionMethod::Default,
                frequency: 1.0,
                salt: 0,
                exclusion: None,
                kind: PlacementKind::DimensionOrigin,
            };
        }
        let spreading = body.at(0);
        let exclusion = spreading.field(4).map(|zone| ExclusionDef {
            other_set: *self
                .set_ids
                .get(zone.at(0).text())
                .unwrap_or_else(|| panic!("the structure set {} is bound", zone.at(0).text())),
            chunk_count: zone.at(1).int(),
        });
        let kind = match kind {
            0 => PlacementKind::ConcentricRings {
                distance: body.at(1).int(),
                spread: body.at(2).int(),
                count: body.at(3).int(),
                preferred_biomes: self.biome_set(body.at(4)),
            },
            _ => PlacementKind::RandomSpread {
                spacing: body.at(1).int(),
                separation: body.at(2).int(),
                triangular: body.at(3).text() == "triangular",
            },
        };
        PlacementDef {
            locate_offset: offset(spreading.at(0)),
            reduction: reduction(spreading.at(1)),
            frequency: spreading.at(2).float(),
            salt: spreading.at(3).int(),
            exclusion,
            kind,
        }
    }
}
