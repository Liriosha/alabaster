use calcite_registries::value::Value;

use crate::feature::defs::{
    ColumnsDef, FeatureDef, FungusDef, NeighborSpreadDef, PatchySquareDef, PillarDef,
};
use crate::tables::features::Features;
use crate::tables::features::blocks::{block_set, direction, predicate, state_id};
use crate::tables::leak;
use crate::tables::values::int_def;

impl Features<'_, '_> {
    pub(super) fn nether(&mut self, kind: &str, body: &Value) -> Option<FeatureDef> {
        Some(match kind {
            "random_neighbor_spread" => {
                FeatureDef::NeighborSpread(leak::value(NeighborSpreadDef {
                    block: self.providers.provider(body.at(0)),
                    accepted: block_set(body.at(1)),
                    can_replace: predicate(body.at(2)),
                    attempts: int_def(body.at(3)),
                    xz_offset: int_def(body.at(4)),
                    y_offset: int_def(body.at(5)),
                }))
            }
            "single_block_pillar" => FeatureDef::Pillar(leak::value(PillarDef {
                block: self.providers.provider(body.at(0)),
                can_replace: predicate(body.at(1)),
                direction: direction(body.at(2)),
                chance: body.at(3).float(),
                cap: body.field(4).map(|cap| self.placed(cap)),
            })),
            "projected_random_patchy_square" => {
                FeatureDef::PatchySquare(leak::value(PatchySquareDef {
                    block: self.providers.provider(body.at(0)),
                    project_through: predicate(body.at(1)),
                    size: int_def(body.at(2)),
                    max_projection: body.at(3).int(),
                }))
            }
            "netherrack_replace_blobs" => FeatureDef::ReplaceBlobs {
                target: state_id(body.at(0)),
                state: state_id(body.at(1)),
                radius: int_def(body.at(2)),
            },
            "delta_feature" => FeatureDef::Delta {
                contents: state_id(body.at(0)),
                rim: state_id(body.at(1)),
                size: int_def(body.at(2)),
                rim_size: int_def(body.at(3)),
            },
            "stepped_column_cluster" => FeatureDef::Columns(leak::value(ColumnsDef {
                block: self.providers.provider(body.at(0)),
                continue_through: predicate(body.at(1)),
                can_replace: predicate(body.at(2)),
                cannot_place_on: block_set(body.at(3)),
                cluster_reach: int_def(body.at(4)),
                column_count: int_def(body.at(5)),
                column_reach: int_def(body.at(6)),
                height: int_def(body.at(7)),
            })),
            "huge_fungus" => FeatureDef::HugeFungus(leak::value(FungusDef {
                base: state_id(body.at(0)),
                stem: state_id(body.at(1)),
                hat: state_id(body.at(2)),
                decor: state_id(body.at(3)),
                replaceable: predicate(body.at(4)),
                planted: body.at(5).boolean(),
            })),
            _ => return None,
        })
    }
}
