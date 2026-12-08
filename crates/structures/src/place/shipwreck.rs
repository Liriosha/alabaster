use calcite_random::RandomSource;
use calcite_worldgen::HeightmapKind;
use calcite_worldgen::template::TemplateLevel;

use crate::geometry::Mirror;
use crate::legacy::LegacyData;
use crate::piece::{Piece, PieceData};
use crate::place::tuning::placement;
use crate::place::{Placing, template_piece};
use crate::tuning::legacy;
use calcite_worldgen::template::classes::is_randomizable_container;
use calcite_worldgen::template::processor::ignore_structure_blocks_and_air;
use calcite_worldgen::template::{PlaceSettings, template};

pub fn post_process<L: TemplateLevel>(piece: &mut Piece, placing: &mut Placing<L>) {
    let PieceData::Template(template_piece) = &mut piece.data else {
        return;
    };
    let tuning = &legacy().shipwreck;
    let LegacyData::Shipwreck {
        beached,
        height_adjusted,
    } = template_piece.extra
    else {
        panic!("shipwreck pieces keep whether they are beached");
    };
    let size = template(template_piece.template).size;
    let too_big = size[0] > tuning.max_region_size || size[1] > tuning.max_region_size;
    if !height_adjusted && !too_big {
        let kind = if beached {
            HeightmapKind::WorldSurfaceWg
        } else {
            HeightmapKind::OceanFloorWg
        };
        let [x, _, z] = template_piece.position;
        let (mut lowest, mut mean) = (placing.level.max_y() + 1, 0);
        let base = size[0] * size[2];
        if base == 0 {
            mean = placing.level.height(kind, x, z);
        } else {
            for each_z in z..z + size[2] {
                for each_x in x..x + size[0] {
                    let height = placing.level.height(kind, each_x, each_z);
                    mean += height;
                    lowest = lowest.min(height);
                }
            }
            mean /= base;
        }
        template_piece.position[1] = if beached {
            lowest - size[1] / 2 - placing.random.next_int_bounded(tuning.beached_sink_range)
        } else {
            mean
        };
        template_piece.extra = LegacyData::Shipwreck {
            beached,
            height_adjusted: true,
        };
    }
    let settings = PlaceSettings {
        mirror: Mirror::None,
        rotation: template_piece.rotation,
        pivot: tuning.pivot,
        ignore_entities: false,
        bounding_box: Some(placing.chunk_bb),
        apply_waterlogging: true,
        known_shape: false,
        finalize_entities: false,
        processors: vec![ignore_structure_blocks_and_air()],
    };
    let (id, position) = (template_piece.template, template_piece.position);
    template_piece::post_process(
        id,
        position,
        &mut piece.bb,
        &settings,
        placing,
        &mut |marker, pos, placing| {
            let Some(table) = placement().loot.shipwreck.get(marker) else {
                return;
            };
            let below = [pos[0], pos[1] - 1, pos[2]];
            let state = placing.level.block(below);
            if state
                .block_entity_type()
                .is_some_and(is_randomizable_container)
            {
                placing.set_loot_table(below, table);
            }
        },
    );
}
