use calcite_random::RandomSource;
use calcite_worldgen::HeightmapKind;

use crate::context::Context;
use crate::generate::Stub;
use crate::geometry::{BoundingBox, Mirror, Rotation, offset, transform};
use crate::kind::PieceKind;
use crate::legacy::LegacyData;
use crate::legacy::simple::on_top_of_chunk_center;
use crate::piece::{Piece, PieceData, TemplatePiece};
use crate::random::random_between_inclusive;
use crate::tuning::{Template, legacy};
use calcite_worldgen::template::template as template_data;

fn random_template(templates: &[Template], random: &mut impl RandomSource) -> Template {
    templates[random.next_int_bounded(templates.len() as i32) as usize]
}

pub fn shipwreck<'g>(ctx: &mut Context, beached: bool) -> Option<Stub<'g>> {
    let heightmap = if beached {
        HeightmapKind::WorldSurfaceWg
    } else {
        HeightmapKind::OceanFloorWg
    };
    on_top_of_chunk_center(ctx, heightmap, move |ctx| {
        let tuning = &legacy().shipwreck;
        let rotation = Rotation::random(&mut ctx.random);
        let start = [ctx.min_block_x(), tuning.start_y, ctx.min_block_z()];
        let templates = if beached {
            &tuning.beached
        } else {
            &tuning.ocean
        };
        let template = random_template(templates, &mut ctx.random);
        let extra = LegacyData::Shipwreck {
            beached,
            height_adjusted: false,
        };
        let mut piece = Piece::template(
            PieceKind::ShipwreckPiece,
            0,
            TemplatePiece::new(template.0, start, rotation, Mirror::None, tuning.pivot).with(extra),
        );
        let size = template_data(template.0).size;
        if size[0] > tuning.max_region_size || size[1] > tuning.max_region_size {
            let bb = piece.bb;
            let height = if beached {
                let min_y = ctx.lowest_y(bb.min_x, bb.x_span(), bb.min_z, bb.z_span());
                min_y - size[1] / 2 - ctx.random.next_int_bounded(tuning.beached_sink_range)
            } else {
                ctx.mean_first_occupied_height(bb.min_x, bb.x_span(), bb.min_z, bb.z_span())
            };
            if let PieceData::Template(template) = &mut piece.data {
                template.position[1] = height;
                template.extra = LegacyData::Shipwreck {
                    beached,
                    height_adjusted: true,
                };
            }
        }
        vec![piece]
    })
}

fn ocean_ruin_piece(
    template: Template,
    position: [i32; 3],
    rotation: Rotation,
    integrity: f32,
    warm: bool,
    large: bool,
) -> Piece {
    let extra = LegacyData::OceanRuin {
        integrity,
        warm,
        large,
    };
    Piece::template(
        PieceKind::OceanRuin,
        0,
        TemplatePiece::new(template.0, position, rotation, Mirror::None, [0; 3]).with(extra),
    )
}

fn add_ocean_ruin(
    ctx: &mut Context,
    pieces: &mut Vec<Piece>,
    position: [i32; 3],
    rotation: Rotation,
    warm: bool,
    large: bool,
    integrity: f32,
) {
    let tuning = &legacy().ocean_ruin;
    if warm {
        let templates = if large {
            &tuning.big_warm
        } else {
            &tuning.warm
        };
        let template = random_template(templates, &mut ctx.random);
        pieces.push(ocean_ruin_piece(
            template, position, rotation, integrity, warm, large,
        ));
        return;
    }
    let (bricks, cracked, mossy) = if large {
        (&tuning.big_brick, &tuning.big_cracked, &tuning.big_mossy)
    } else {
        (&tuning.brick, &tuning.cracked, &tuning.mossy)
    };
    let index = ctx.random.next_int_bounded(bricks.len() as i32) as usize;
    pieces.push(ocean_ruin_piece(
        bricks[index],
        position,
        rotation,
        integrity,
        warm,
        large,
    ));
    pieces.push(ocean_ruin_piece(
        cracked[index],
        position,
        rotation,
        tuning.cracked_integrity,
        warm,
        large,
    ));
    pieces.push(ocean_ruin_piece(
        mossy[index],
        position,
        rotation,
        tuning.mossy_integrity,
        warm,
        large,
    ));
}

fn next_int(random: &mut impl RandomSource, min: i32, max: i32) -> i32 {
    if min >= max {
        min
    } else {
        random_between_inclusive(random, min, max)
    }
}

fn cluster_positions(random: &mut impl RandomSource, [x, y, z]: [i32; 3]) -> Vec<[i32; 3]> {
    let mut positions = Vec::with_capacity(8);
    let mut push = |dx: i32, dz: i32| positions.push([x + dx, y, z + dz]);
    let a = -16 + next_int(random, 1, 8);
    let b = 16 + next_int(random, 1, 7);
    push(a, b);
    let a = -16 + next_int(random, 1, 8);
    let b = next_int(random, 1, 7);
    push(a, b);
    let a = -16 + next_int(random, 1, 8);
    let b = -16 + next_int(random, 4, 8);
    push(a, b);
    let a = next_int(random, 1, 7);
    let b = 16 + next_int(random, 1, 7);
    push(a, b);
    let a = next_int(random, 1, 7);
    let b = -16 + next_int(random, 4, 6);
    push(a, b);
    let a = 16 + next_int(random, 1, 7);
    let b = 16 + next_int(random, 3, 8);
    push(a, b);
    let a = 16 + next_int(random, 1, 7);
    let b = next_int(random, 1, 7);
    push(a, b);
    let a = 16 + next_int(random, 1, 7);
    let b = -16 + next_int(random, 4, 8);
    push(a, b);
    positions
}

fn add_cluster(
    ctx: &mut Context,
    pieces: &mut Vec<Piece>,
    rotation: Rotation,
    [x, _, z]: [i32; 3],
    warm: bool,
) {
    let tuning = &legacy().ocean_ruin;
    let parent = [x, tuning.start_y, z];
    let parent_corner = offset(
        transform(tuning.large_corner, Mirror::None, rotation, [0; 3]),
        parent,
    );
    let parent_bb = BoundingBox::from_corners(parent, parent_corner);
    let bottom_left = [
        parent[0].min(parent_corner[0]),
        parent[1],
        parent[2].min(parent_corner[2]),
    ];
    let mut positions = cluster_positions(&mut ctx.random, bottom_left);
    let ruins = next_int(&mut ctx.random, tuning.cluster_min, tuning.cluster_max);
    for _ in 0..ruins {
        if positions.is_empty() {
            continue;
        }
        let index = ctx.random.next_int_bounded(positions.len() as i32) as usize;
        let position = positions.remove(index);
        let next_rotation = Rotation::random(&mut ctx.random);
        let corner = offset(
            transform(tuning.small_corner, Mirror::None, next_rotation, [0; 3]),
            position,
        );
        if !BoundingBox::from_corners(position, corner).intersects(&parent_bb) {
            add_ocean_ruin(
                ctx,
                pieces,
                position,
                next_rotation,
                warm,
                false,
                tuning.small_integrity,
            );
        }
    }
}

pub fn ocean_ruin<'g>(
    ctx: &mut Context,
    warm: bool,
    large_probability: f32,
    cluster_probability: f32,
) -> Option<Stub<'g>> {
    on_top_of_chunk_center(ctx, HeightmapKind::OceanFloorWg, move |ctx| {
        let tuning = &legacy().ocean_ruin;
        let position = [ctx.min_block_x(), tuning.start_y, ctx.min_block_z()];
        let rotation = Rotation::random(&mut ctx.random);
        let large = ctx.random.next_float() <= large_probability;
        let integrity = if large {
            tuning.large_integrity
        } else {
            tuning.small_integrity
        };
        let mut pieces = Vec::new();
        add_ocean_ruin(ctx, &mut pieces, position, rotation, warm, large, integrity);
        if large && ctx.random.next_float() <= cluster_probability {
            add_cluster(ctx, &mut pieces, rotation, position, warm);
        }
        pieces
    })
}
