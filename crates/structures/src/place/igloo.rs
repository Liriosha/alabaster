use calcite_data::BlockState;
use calcite_worldgen::HeightmapKind;
use calcite_worldgen::template::TemplateLevel;

use crate::geometry::{Mirror, offset, transform};
use crate::piece::{Piece, PieceData};
use crate::place::tuning::placement;
use crate::place::{Placing, template_piece};
use crate::tuning::legacy;
use calcite_worldgen::template::PlaceSettings;
use calcite_worldgen::template::processor::ignore_structure_blocks;
use calcite_worldgen::{block, state};

const UPDATE_ALL: u32 = 3;
const ENTRANCE: [i32; 3] = [3, 0, 0];
const TRAPDOOR: [i32; 3] = [3, 0, 5];

pub fn post_process<L: TemplateLevel>(piece: &mut Piece, placing: &mut Placing<L>) {
    let PieceData::Template(template) = &piece.data else {
        return;
    };
    let tuning = &legacy().igloo;
    let part = [&tuning.top, &tuning.ladder, &tuning.laboratory]
        .into_iter()
        .find(|part| part.template.0 == template.template)
        .expect("igloo pieces use the igloo templates");
    let settings = PlaceSettings {
        mirror: Mirror::None,
        rotation: template.rotation,
        pivot: part.pivot,
        ignore_entities: false,
        bounding_box: Some(placing.chunk_bb),
        apply_waterlogging: false,
        known_shape: false,
        finalize_entities: false,
        processors: vec![ignore_structure_blocks()],
    };
    let relative = |pos: [i32; 3]| transform(pos, Mirror::None, template.rotation, part.pivot);
    let entrance = offset(
        template.position,
        relative([
            ENTRANCE[0] - part.offset[0],
            ENTRANCE[1],
            ENTRANCE[2] - part.offset[2],
        ]),
    );
    let height = placing
        .level
        .height(HeightmapKind::WorldSurfaceWg, entrance[0], entrance[2]);
    let position = offset(template.position, [0, height - tuning.start_y - 1, 0]);
    let (id, top) = (template.template, part.template.0 == tuning.top.template.0);
    template_piece::post_process(
        id,
        position,
        &mut piece.bb,
        &settings,
        placing,
        &mut |marker, pos, placing| {
            if marker == "chest" {
                placing.set_block(pos, BlockState::AIR, UPDATE_ALL);
                let below = [pos[0], pos[1] - 1, pos[2]];
                let chest = placing.level.block(below);
                if chest.block() == block!("minecraft:chest")
                    || chest.block() == block!("minecraft:trapped_chest")
                {
                    placing.set_loot_table(below, &placement().loot.igloo);
                }
            }
        },
    );
    if top {
        let trapdoor = offset(position, relative(TRAPDOOR));
        let below = placing
            .level
            .block([trapdoor[0], trapdoor[1] - 1, trapdoor[2]]);
        if !below.is_air() && below.block() != block!("minecraft:ladder") {
            placing.set_block(trapdoor, state!("minecraft:snow_block"), UPDATE_ALL);
        }
    }
}
