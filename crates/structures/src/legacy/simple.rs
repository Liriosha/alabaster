use calcite_random::{LegacyRandom, RandomSource};
use calcite_worldgen::HeightmapKind;

use crate::context::Context;
use crate::generate::Stub;
use crate::geometry::{BoundingBox, Mirror, Rotation, offset, random_horizontal};
use crate::kind::PieceKind;
use crate::legacy::{LegacyData, ScatteredData};
use crate::piece::{Piece, TemplatePiece};
use crate::tuning::{Placed, legacy};

const BURIED_TREASURE_Y: i32 = 90;
const BURIED_TREASURE_OFFSET: i32 = 9;
const SCATTERED_FLOOR: i32 = 64;

#[derive(Clone, Copy)]
pub struct Scattered {
    kind: PieceKind,
    size: [i32; 3],
}

pub const DESERT_PYRAMID: Scattered = Scattered {
    kind: PieceKind::DesertPyramidPiece,
    size: [21, 15, 21],
};
pub const JUNGLE_TEMPLE: Scattered = Scattered {
    kind: PieceKind::JunglePyramidPiece,
    size: [12, 10, 15],
};
pub const SWAMP_HUT: Scattered = Scattered {
    kind: PieceKind::SwamplandHut,
    size: [7, 7, 9],
};

pub fn on_top_of_chunk_center<'g>(
    ctx: &mut Context,
    kind: HeightmapKind,
    generator: impl FnOnce(&mut Context) -> Vec<Piece> + 'g,
) -> Option<Stub<'g>> {
    if !ctx.could_valid_biome_exist_on_top_of_chunk_center() {
        return None;
    }
    Some(Stub::new(ctx.on_top_of_chunk_center(kind), generator))
}

pub fn buried_treasure<'g>(ctx: &mut Context) -> Option<Stub<'g>> {
    on_top_of_chunk_center(ctx, HeightmapKind::OceanFloorWg, |ctx| {
        let position = [
            ctx.block_x(BURIED_TREASURE_OFFSET),
            BURIED_TREASURE_Y,
            ctx.block_z(BURIED_TREASURE_OFFSET),
        ];
        vec![Piece::new(
            PieceKind::BuriedTreasurePiece,
            0,
            BoundingBox::at(position),
        )]
    })
}

fn scattered_piece(ctx: &mut Context, scattered: Scattered) -> Piece {
    let corner = [ctx.min_block_x(), ctx.min_block_z()];
    scattered_piece_at(&mut ctx.random, corner, scattered)
}

pub fn scattered_piece_at(
    random: &mut LegacyRandom,
    [west, north]: [i32; 2],
    scattered: Scattered,
) -> Piece {
    let direction = random_horizontal(random);
    let bb = BoundingBox::piece_box([west, SCATTERED_FLOOR, north], direction, scattered.size);
    let data = LegacyData::Scattered(ScatteredData::new(scattered.size));
    Piece::oriented(scattered.kind, 0, bb, direction, data)
}

pub fn single_piece<'g>(ctx: &mut Context, scattered: Scattered) -> Option<Stub<'g>> {
    if !ctx.could_valid_biome_exist_on_top_of_chunk_center() {
        return None;
    }
    let [width, _, depth] = scattered.size;
    if ctx.lowest_y(ctx.min_block_x(), ctx.min_block_z(), width, depth) < ctx.dimension.sea_level()
    {
        return None;
    }
    let position = ctx.on_top_of_chunk_center(HeightmapKind::WorldSurfaceWg);
    Some(Stub::new(position, move |ctx| {
        vec![scattered_piece(ctx, scattered)]
    }))
}

pub fn swamp_hut<'g>(ctx: &mut Context) -> Option<Stub<'g>> {
    on_top_of_chunk_center(ctx, HeightmapKind::WorldSurfaceWg, |ctx| {
        vec![scattered_piece(ctx, SWAMP_HUT)]
    })
}

fn igloo_piece(part: &Placed, start: [i32; 3], rotation: Rotation, depth: i32) -> Piece {
    let [x, y, z] = offset(start, part.offset);
    let template = TemplatePiece::new(
        part.template.0,
        [x, y - depth, z],
        rotation,
        Mirror::None,
        part.pivot,
    );
    Piece::template(PieceKind::Igloo, 0, template)
}

pub fn igloo<'g>(ctx: &mut Context) -> Option<Stub<'g>> {
    on_top_of_chunk_center(ctx, HeightmapKind::WorldSurfaceWg, |ctx| {
        let tuning = &legacy().igloo;
        let start = [ctx.min_block_x(), tuning.start_y, ctx.min_block_z()];
        let rotation = Rotation::random(&mut ctx.random);
        let mut pieces = Vec::new();
        if ctx.random.next_double() < tuning.basement_chance {
            let depth = ctx.random.next_int_bounded(tuning.depth_range) + tuning.min_depth;
            pieces.push(igloo_piece(&tuning.laboratory, start, rotation, depth * 3));
            for segment in 0..depth - 1 {
                pieces.push(igloo_piece(&tuning.ladder, start, rotation, segment * 3));
            }
        }
        pieces.push(igloo_piece(&tuning.top, start, rotation, 0));
        pieces
    })
}

pub fn nether_fossil_pieces(ctx: &mut Context, position: [i32; 3]) -> Vec<Piece> {
    let templates = &legacy().nether_fossil.templates;
    let rotation = Rotation::random(&mut ctx.random);
    let template = templates[ctx.random.next_int_bounded(templates.len() as i32) as usize];
    vec![Piece::template(
        PieceKind::NetherFossil,
        0,
        TemplatePiece::new(template.0, position, rotation, Mirror::None, [0; 3]),
    )]
}
