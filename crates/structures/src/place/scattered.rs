use calcite_worldgen::HeightmapKind;
use calcite_worldgen::feature::LevelReader;

use crate::geometry::BoundingBox;
use crate::legacy::{LegacyData, ScatteredData};
use crate::piece::Piece;

const PROBE_Y: i32 = 64;

pub fn data(piece: &mut Piece) -> (&mut BoundingBox, &mut ScatteredData) {
    let crate::piece::PieceData::Legacy(LegacyData::Scattered(data)) = &mut piece.data else {
        panic!("{} is not a scattered feature piece", piece.kind.id());
    };
    (&mut piece.bb, data)
}

pub fn update_average_ground_height(
    piece: &mut Piece,
    region: &impl LevelReader,
    chunk_bb: &BoundingBox,
    offset: i32,
) -> bool {
    let (bb, data) = data(piece);
    if data.height_position >= 0 {
        return true;
    }
    let mut total = 0;
    let mut count = 0;
    for z in bb.min_z..=bb.max_z {
        for x in bb.min_x..=bb.max_x {
            if chunk_bb.is_inside([x, PROBE_Y, z]) {
                total += region.height(HeightmapKind::MotionBlockingNoLeaves, x, z);
                count += 1;
            }
        }
    }
    if count == 0 {
        return false;
    }
    data.height_position = total / count;
    bb.move_by(0, data.height_position - bb.min_y + offset, 0);
    true
}

pub fn update_height_position_to_lowest_ground_height(
    piece: &mut Piece,
    region: &impl LevelReader,
    offset: i32,
) -> bool {
    let (bb, data) = data(piece);
    if data.height_position >= 0 {
        return true;
    }
    let mut lowest = region.max_y() + 1;
    for z in bb.min_z..=bb.max_z {
        for x in bb.min_x..=bb.max_x {
            lowest = lowest.min(region.height(HeightmapKind::MotionBlockingNoLeaves, x, z));
        }
    }
    data.height_position = lowest;
    bb.move_by(0, data.height_position - bb.min_y + offset, 0);
    true
}
