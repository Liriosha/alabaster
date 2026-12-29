use calcite_data::{BlockState, Direction};
use calcite_random::RandomSource;
use calcite_worldgen::feature::traits::is_liquid;
use calcite_worldgen::state;
use calcite_worldgen::template::PlaceSettings;
use calcite_worldgen::template::TemplateLevel;
use calcite_worldgen::template::processor::ignore_structure_blocks;
use calcite_worldgen::template::states::with;

use crate::piece::{Piece, PieceData, bounding_box};
use crate::place::builder::UPDATE_CLIENTS;
use crate::place::tuning::placement;
use crate::place::{Placing, template_piece};

const CHEST: &str = "Chest";
const FACING: &str = "facing";
const SIDES: [(&str, Direction); 4] = [
    ("ChestWest", Direction::West),
    ("ChestEast", Direction::East),
    ("ChestSouth", Direction::South),
    ("ChestNorth", Direction::North),
];

fn spawn<L: TemplateLevel>(placing: &mut Placing<L>, kind: &'static str, pos: [i32; 3]) {
    placing.spawn_mob(kind, pos, true);
    placing.set_block(pos, BlockState::AIR, UPDATE_CLIENTS);
}

fn marker<L: TemplateLevel>(
    name: &str,
    pos: [i32; 3],
    placing: &mut Placing<L>,
    rotation: crate::geometry::Rotation,
) {
    let tuning = &placement().mansion;
    if name.starts_with(CHEST) {
        let mut chest = state!("minecraft:chest");
        if let Some((_, side)) = SIDES.iter().find(|(marker, _)| *marker == name) {
            chest = with(chest, FACING, rotation.rotate(*side).name());
        }
        placing.chest_at(pos, &placement().loot.woodland_mansion, chest);
        return;
    }
    let (kind, count) = match name {
        "Mage" => (tuning.mage.as_str(), 1),
        "Warrior" => (tuning.warrior.as_str(), 1),
        "Group of Allays" => (
            tuning.allay.as_str(),
            placing.level_random(|random| random.next_int_bounded(tuning.allay_groups)) + 1,
        ),
        _ => return,
    };
    for _ in 0..count {
        spawn(placing, kind, pos);
    }
}

pub fn post_process<L: TemplateLevel>(piece: &mut Piece, placing: &mut Placing<L>) {
    let PieceData::Template(room) = &piece.data else {
        return;
    };
    let settings = PlaceSettings {
        mirror: room.mirror,
        rotation: room.rotation,
        pivot: room.pivot,
        ignore_entities: true,
        bounding_box: Some(placing.chunk_bb),
        apply_waterlogging: true,
        known_shape: false,
        finalize_entities: false,
        processors: vec![ignore_structure_blocks()],
    };
    let (id, position, rotation) = (room.template, room.position, room.rotation);
    template_piece::post_process(
        id,
        position,
        &mut piece.bb,
        &settings,
        placing,
        &mut |name, pos, placing| marker(name, pos, placing, rotation),
    );
}

pub fn after_place<L: TemplateLevel>(pieces: &[Piece], placing: &mut Placing<L>) {
    let whole = bounding_box(pieces);
    let chunk = placing.chunk_bb;
    let start_y = whole.min_y;
    let min_y = placing.level.min_y();
    for x in chunk.min_x..=chunk.max_x {
        for z in chunk.min_z..=chunk.max_z {
            let top = [x, start_y, z];
            if placing.level.is_empty_block(top)
                || !whole.is_inside(top)
                || !pieces.iter().any(|piece| piece.bb.is_inside(top))
            {
                continue;
            }
            for y in (min_y + 1..start_y).rev() {
                let pos = [x, y, z];
                if !placing.level.is_empty_block(pos) && !is_liquid(placing.level.block(pos)) {
                    break;
                }
                placing.set_block(pos, state!("minecraft:cobblestone"), UPDATE_CLIENTS);
            }
        }
    }
}
