use calcite_random::{LegacyRandom, PositionalRandomFactory, RandomSource};
use calcite_worldgen::template::TemplateLevel;

use crate::geometry::{Mirror, Rotation, template_box};
use crate::piece::{Piece, PieceData};
use crate::place::{Placing, template_piece};
use calcite_worldgen::state;
use calcite_worldgen::template::processor::ignore_structure_blocks_and_air;
use calcite_worldgen::template::states::rotate;
use calcite_worldgen::template::{PlaceSettings, template};

const UPDATE_CLIENTS: u32 = 2;
const DRIED_GHAST_CHANCE: f32 = 0.5;

pub fn post_process<L: TemplateLevel>(piece: &mut Piece, placing: &mut Placing<L>) {
    let PieceData::Template(fossil) = &piece.data else {
        return;
    };
    let size = template(fossil.template).size;
    let fossil_bb = template_box(
        fossil.position,
        fossil.rotation,
        fossil.pivot,
        Mirror::None,
        size,
    );
    placing.chunk_bb.encapsulate(&fossil_bb);
    let settings = PlaceSettings {
        mirror: Mirror::None,
        rotation: fossil.rotation,
        pivot: fossil.pivot,
        ignore_entities: false,
        bounding_box: Some(placing.chunk_bb),
        apply_waterlogging: true,
        known_shape: false,
        finalize_entities: false,
        processors: vec![ignore_structure_blocks_and_air()],
    };
    let (id, position) = (fossil.template, fossil.position);
    template_piece::post_process(
        id,
        position,
        &mut piece.bb,
        &settings,
        placing,
        &mut |_, _, _| {},
    );
    let [x, y, z] = fossil_bb.center();
    let mut random = LegacyRandom::new(placing.seed)
        .fork_positional()
        .at(x, y, z);
    if random.next_float() < DRIED_GHAST_CHANCE {
        let x = fossil_bb.min_x + random.next_int_bounded(fossil_bb.x_span());
        let z = fossil_bb.min_z + random.next_int_bounded(fossil_bb.z_span());
        let pos = [x, fossil_bb.min_y, z];
        if placing.level.block(pos).is_air() && placing.chunk_bb.is_inside(pos) {
            let ghast = rotate(
                state!("minecraft:dried_ghast"),
                Rotation::random(&mut random),
            );
            placing.set_block(pos, ghast, UPDATE_CLIENTS);
        }
    }
}
