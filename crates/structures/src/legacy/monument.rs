use calcite_data::Direction;
use calcite_worldgen::HeightmapKind;

use crate::context::{Context, biome_mask};
use crate::definition::biome_tag;
use crate::generate::Stub;
use crate::geometry::{BoundingBox, random_horizontal};
use crate::kind::PieceKind;
use crate::legacy::LegacyData;
use crate::legacy::simple::on_top_of_chunk_center;
use crate::live::PerTagGeneration;
use crate::piece::Piece;

const SURROUNDING_TAG: &str = "minecraft:required_ocean_monument_surrounding";
const CENTER_OFFSET: i32 = 9;
const BIOME_RANGE: i32 = 29;
const BUILDING_Y: i32 = 39;
const BUILDING_SIZE: [i32; 3] = [58, 23, 58];

fn surrounding() -> std::sync::Arc<calcite_worldgen::biome_manager::BiomeMask> {
    static MASK: PerTagGeneration<calcite_worldgen::biome_manager::BiomeMask> =
        PerTagGeneration::new();
    MASK.get(|| biome_mask(&biome_tag(SURROUNDING_TAG)))
}

pub fn ocean_monument<'g>(ctx: &mut Context) -> Option<Stub<'g>> {
    let center = [
        ctx.block_x(CENTER_OFFSET),
        ctx.dimension.sea_level(),
        ctx.block_z(CENTER_OFFSET),
    ];
    if !ctx
        .biomes_within(center, BIOME_RANGE)
        .is_within(&surrounding())
    {
        return None;
    }
    on_top_of_chunk_center(ctx, HeightmapKind::OceanFloorWg, |ctx| {
        let west = ctx.min_block_x() - BIOME_RANGE;
        let north = ctx.min_block_z() - BIOME_RANGE;
        let direction = random_horizontal(&mut ctx.random);
        let bb = building_box(west, north, direction);
        vec![Piece::oriented(
            PieceKind::OceanMonumentBuilding,
            0,
            bb,
            direction,
            LegacyData::None,
        )]
    })
}

pub fn building_box(west: i32, north: i32, direction: Direction) -> BoundingBox {
    BoundingBox::piece_box([west, BUILDING_Y, north], direction, BUILDING_SIZE)
}
