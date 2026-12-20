use std::sync::LazyLock;

use calcite_data::{Block, Direction};
use calcite_random::RandomSource;

use crate::chunk::HeightmapKind;
use crate::feature::LevelReader;
use crate::feature::blocks::block;
use crate::feature::defs::{FossilDef, TemplateFeatureDef};
use crate::template::geometry::{
    BoundingBox, Mirror, Rotation, rotated_size, template_box, zero_position,
};
use crate::template::processor::processor_list;
use crate::template::{
    PlaceSettings, SettingsRandom, Target, TemplateId, TemplateLevel, place_in_world, template,
};

const UPDATE_ALL: u32 = 3;
const FOSSIL_FLAGS: u32 = 260;
const FOSSIL_DEPTH: i32 = 15;
const FOSSIL_DEPTH_SPREAD: i32 = 10;
const FOSSIL_FLOOR: i32 = 10;
const FOSSIL_MARGIN: i32 = 16;

fn settings(
    rotation: Rotation,
    bounding_box: Option<BoundingBox>,
    processors: Option<u16>,
) -> PlaceSettings<'static> {
    PlaceSettings {
        mirror: Mirror::None,
        rotation,
        pivot: [0; 3],
        ignore_entities: false,
        bounding_box,
        apply_waterlogging: true,
        known_shape: false,
        finalize_entities: false,
        processors: processors.map_or(Vec::new(), |list| processor_list(list).iter().collect()),
    }
}

fn place<L: TemplateLevel>(
    id: TemplateId,
    position: [i32; 3],
    settings: &PlaceSettings,
    level: &mut L,
    random: &mut L::Random,
    flags: u32,
) -> bool {
    let mut target = Target {
        level,
        random,
        settings_random: SettingsRandom::Placement,
        spawning: None,
    };
    place_in_world(id, position, position, settings, &mut target, flags)
}

fn rotated_offset(rotation: Rotation, negative: Direction, size: i32) -> [i32; 3] {
    rotation
        .rotate(negative)
        .offset()
        .map(|unit| unit * (size / 2))
}

pub fn place_template<L: TemplateLevel>(
    def: &TemplateFeatureDef,
    level: &mut L,
    random: &mut L::Random,
    origin: [i32; 3],
) -> bool {
    let entry = def.templates.pick(random);
    let rotation = entry.rotations[random.next_int_bounded(entry.rotations.len() as i32) as usize];
    let [size_x, _, size_z] = template(entry.template).size;
    let [ox, _, oz] = rotated_offset(rotation, Direction::West, size_x);
    let [px, _, pz] = rotated_offset(rotation, Direction::North, size_z);
    let position = [origin[0] + ox + px, origin[1], origin[2] + oz + pz];
    place(
        entry.template,
        position,
        &settings(rotation, None, def.processors),
        level,
        random,
        UPDATE_ALL,
    )
}

static LAVA: LazyLock<Block> = LazyLock::new(|| block("minecraft:lava"));
static WATER: LazyLock<Block> = LazyLock::new(|| block("minecraft:water"));

fn empty_corners(level: &impl LevelReader, bounds: &BoundingBox) -> i32 {
    let mut count = 0;
    for x in [bounds.min_x, bounds.max_x] {
        for y in [bounds.min_y, bounds.max_y] {
            for z in [bounds.min_z, bounds.max_z] {
                let state = level.block([x, y, z]);
                if state.is_air() || state.block() == *LAVA || state.block() == *WATER {
                    count += 1;
                }
            }
        }
    }
    count
}

pub fn place_fossil<L: TemplateLevel>(
    def: &FossilDef,
    level: &mut L,
    random: &mut L::Random,
    origin: [i32; 3],
) -> bool {
    let rotation = Rotation::random(random);
    let index = random.next_int_bounded(def.fossils.len() as i32) as usize;
    let (fossil, overlay) = (def.fossils[index], def.overlays[index]);
    let [chunk_x, chunk_z] = [origin[0] >> 4 << 4, origin[2] >> 4 << 4];
    let bounding_box = BoundingBox::new(
        chunk_x - FOSSIL_MARGIN,
        level.min_y(),
        chunk_z - FOSSIL_MARGIN,
        chunk_x + 15 + FOSSIL_MARGIN,
        level.max_y(),
        chunk_z + 15 + FOSSIL_MARGIN,
    );
    let base_size = template(fossil).size;
    let [size_x, _, size_z] = rotated_size(base_size, rotation);
    let low = [origin[0] - size_x / 2, origin[1], origin[2] - size_z / 2];
    let mut lowest = origin[1];
    for x in 0..size_x {
        for z in 0..size_z {
            lowest = lowest.min(level.height(HeightmapKind::OceanFloorWg, low[0] + x, low[2] + z));
        }
    }
    let target_y = (lowest - FOSSIL_DEPTH - random.next_int_bounded(FOSSIL_DEPTH_SPREAD))
        .max(level.min_y() + FOSSIL_FLOOR);
    let position = zero_position(
        [low[0], target_y, low[2]],
        Mirror::None,
        rotation,
        base_size,
    );
    let bounds = template_box(position, rotation, [0; 3], Mirror::None, base_size);
    if empty_corners(level, &bounds) > def.max_empty_corners {
        return false;
    }
    let base = settings(rotation, Some(bounding_box), Some(def.fossil_processors));
    place(fossil, position, &base, level, random, FOSSIL_FLAGS);
    let top = settings(rotation, Some(bounding_box), Some(def.overlay_processors));
    place(overlay, position, &top, level, random, FOSSIL_FLAGS);
    true
}
