use calcite_data::Direction;
use calcite_nbt::{Compound, Tag};
use calcite_worldgen::template::TemplateLevel;

use crate::geometry::Mirror;
use crate::legacy::LegacyData;
use crate::piece::{Piece, PieceData};
use crate::place::tuning::placement;
use crate::place::{Placing, SpawnedEntity, template_piece};
use calcite_worldgen::template::PlaceSettings;
use calcite_worldgen::template::classes::is_randomizable_container;
use calcite_worldgen::template::processor::{
    ignore_structure_blocks, ignore_structure_blocks_and_air,
};

const SPAWNABLE_HEIGHT: i32 = 20_000_000;
const WORLD_BORDER: i32 = 30_000_000;
const FRAME_OFFSET: f64 = -0.46875;
const FRAME_DEPTH: f64 = 0.0625;
const FRAME_WIDTH: f64 = 0.75;
const FRAME_ITEM: &str = "minecraft:elytra";
const QUARTER_TURN: f32 = 90.0;

fn spawnable([x, y, z]: [i32; 3]) -> bool {
    (-SPAWNABLE_HEIGHT..SPAWNABLE_HEIGHT).contains(&y)
        && (-WORLD_BORDER..WORLD_BORDER).contains(&x)
        && (-WORLD_BORDER..WORLD_BORDER).contains(&z)
}

fn item_frame_position(pos: [i32; 3], facing: Direction) -> [f64; 3] {
    let normal = facing.offset();
    std::array::from_fn(|axis| {
        let center = f64::from(pos[axis]) + 0.5 + FRAME_OFFSET * f64::from(normal[axis]);
        let size = if normal[axis] != 0 {
            FRAME_DEPTH
        } else {
            FRAME_WIDTH
        };
        let (min, max) = (center - size / 2.0, center + size / 2.0);
        min + 0.5 * (max - min)
    })
}

fn horizontal_index(facing: Direction) -> u8 {
    match facing {
        Direction::South => 0,
        Direction::West => 1,
        Direction::North => 2,
        _ => 3,
    }
}

fn elytra_frame(pos: [i32; 3], facing: Direction) -> SpawnedEntity {
    let mut frame = SpawnedEntity::new(
        "minecraft:item_frame",
        item_frame_position(pos, facing),
        None,
    );
    let mut item = Compound::new();
    item.insert("id".to_owned(), Tag::String(FRAME_ITEM.to_owned()));
    item.insert("count".to_owned(), Tag::Int(1));
    let yaw = f32::from(horizontal_index(facing)) * QUARTER_TURN;
    let tag = &mut frame.tag;
    tag.insert(
        "Rotation".to_owned(),
        Tag::List(vec![Tag::Float(yaw), Tag::Float(0.0)]),
    );
    tag.insert("block_pos".to_owned(), Tag::IntArray(pos.to_vec()));
    tag.insert("Item".to_owned(), Tag::Compound(item));
    tag.insert("ItemRotation".to_owned(), Tag::Byte(0));
    tag.insert("ItemDropChance".to_owned(), Tag::Float(1.0));
    tag.insert("Facing".to_owned(), Tag::Byte(facing as i8));
    tag.insert("Invisible".to_owned(), Tag::Byte(0));
    tag.insert("Fixed".to_owned(), Tag::Byte(0));
    frame
}

fn marker<L: TemplateLevel>(
    name: &str,
    pos: [i32; 3],
    placing: &mut Placing<L>,
    facing: Direction,
) {
    if name.starts_with("Chest") {
        let chest = [pos[0], pos[1] - 1, pos[2]];
        let state = placing.level.block(chest);
        if placing.chunk_bb.is_inside(chest)
            && state
                .block_entity_type()
                .is_some_and(is_randomizable_container)
        {
            placing.set_loot_table(chest, &placement().loot.end_city);
        }
    } else if placing.chunk_bb.is_inside(pos) && spawnable(pos) {
        let center = [
            f64::from(pos[0]) + 0.5,
            f64::from(pos[1]),
            f64::from(pos[2]) + 0.5,
        ];
        let spawned = if name.starts_with("Sentry") {
            SpawnedEntity::new("minecraft:shulker", center, None)
        } else if name.starts_with("Elytra") {
            elytra_frame(pos, facing)
        } else {
            return;
        };
        placing.entities.extend(placing.level.join(spawned));
    }
}

pub fn post_process<L: TemplateLevel>(piece: &mut Piece, placing: &mut Placing<L>) {
    let PieceData::Template(city) = &piece.data else {
        return;
    };
    let LegacyData::EndCity { overwrite } = city.extra else {
        panic!("end city pieces keep whether they overwrite");
    };
    let settings = PlaceSettings {
        mirror: Mirror::None,
        rotation: city.rotation,
        pivot: city.pivot,
        ignore_entities: true,
        bounding_box: Some(placing.chunk_bb),
        apply_waterlogging: true,
        known_shape: false,
        finalize_entities: false,
        processors: vec![if overwrite {
            ignore_structure_blocks()
        } else {
            ignore_structure_blocks_and_air()
        }],
    };
    let facing = city.rotation.rotate(Direction::South);
    let (id, position) = (city.template, city.position);
    template_piece::post_process(
        id,
        position,
        &mut piece.bb,
        &settings,
        placing,
        &mut |name, pos, placing| marker(name, pos, placing, facing),
    );
}
