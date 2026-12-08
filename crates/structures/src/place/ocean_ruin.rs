use calcite_worldgen::template::TemplateLevel;
use std::sync::LazyLock;

use calcite_data::BlockState;
use calcite_worldgen::HeightmapKind;
use calcite_worldgen::feature::LevelReader;
use calcite_worldgen::tags::BlockTag;

use crate::geometry::{Mirror, offset, transform};
use crate::legacy::LegacyData;
use crate::piece::{Piece, PieceData};
use crate::place::mobs::DROWNED;
use crate::place::tuning::{Archaeology, placement};
use crate::place::{Placing, template_piece};
use calcite_worldgen::feature::defs::{BlockId, IntDef, RuleTestDef};
use calcite_worldgen::template::processor::rules::{Modifier, PosTest, Rule};
use calcite_worldgen::template::processor::{Processor, ignore_structure_blocks_and_air};
use calcite_worldgen::template::states::with;
use calcite_worldgen::template::{PlaceSettings, template};
use calcite_worldgen::{block, state};

const UPDATE_CLIENTS: u32 = 2;
const MAX_MIN_Y: i32 = 512;

static ICE: LazyLock<BlockTag> = LazyLock::new(|| BlockTag::load("minecraft:ice"));
static WARM: LazyLock<Processor> =
    LazyLock::new(|| archaeology(&placement().ocean_ruin.warm_archaeology));
static COLD: LazyLock<Processor> =
    LazyLock::new(|| archaeology(&placement().ocean_ruin.cold_archaeology));

fn archaeology(tuning: &'static Archaeology) -> Processor {
    let rule = Rule {
        input: RuleTestDef::Block(BlockId(tuning.candidate.0)),
        location: RuleTestDef::AlwaysTrue,
        position: PosTest::Always,
        output: tuning.replacement.0.default_state(),
        modifier: Modifier::AppendLoot(&tuning.loot_table),
    };
    Processor::Capped {
        delegate: Box::new(Processor::Rule(vec![rule])),
        limit: IntDef::Constant(tuning.limit),
    }
}

fn ruin_height(region: &impl LevelReader, pos: [i32; 3], corner: [i32; 3]) -> i32 {
    let top = pos[1] - 1;
    let (mut lowest, mut area) = (MAX_MIN_Y, 0);
    for z in pos[2].min(corner[2])..=pos[2].max(corner[2]) {
        for x in pos[0].min(corner[0])..=pos[0].max(corner[0]) {
            let mut floor = pos[1] - 1;
            loop {
                let state = region.block([x, floor, z]);
                let sinks = state.is_air()
                    || region.fluid([x, floor, z]).is_water()
                    || ICE.contains(state.block());
                if !sinks || floor <= region.min_y() + 1 {
                    break;
                }
                floor -= 1;
            }
            lowest = lowest.min(floor);
            if floor < top - 2 {
                area += 1;
            }
        }
    }
    let width = (pos[0] - corner[0]).abs();
    if top - lowest > 2 && area > width - 2 {
        lowest + 1
    } else {
        pos[1]
    }
}

pub fn post_process<L: TemplateLevel>(piece: &mut Piece, placing: &mut Placing<L>) {
    let PieceData::Template(ruin) = &mut piece.data else {
        return;
    };
    let LegacyData::OceanRuin {
        integrity,
        warm,
        large,
    } = ruin.extra
    else {
        panic!("ocean ruin pieces keep their integrity and kind");
    };
    let [x, _, z] = ruin.position;
    ruin.position[1] = placing.level.height(HeightmapKind::OceanFloorWg, x, z);
    let size = template(ruin.template).size;
    let corner = offset(
        transform(
            [size[0] - 1, 0, size[2] - 1],
            Mirror::None,
            ruin.rotation,
            [0; 3],
        ),
        ruin.position,
    );
    ruin.position[1] = ruin_height(&*placing.level, ruin.position, corner);
    let rot = Processor::BlockRot {
        rottable: None,
        integrity,
    };
    let settings = PlaceSettings {
        mirror: Mirror::None,
        rotation: ruin.rotation,
        pivot: ruin.pivot,
        ignore_entities: false,
        bounding_box: Some(placing.chunk_bb),
        apply_waterlogging: true,
        known_shape: false,
        finalize_entities: false,
        processors: vec![
            &rot,
            ignore_structure_blocks_and_air(),
            if warm { &WARM } else { &COLD },
        ],
    };
    let (id, position) = (ruin.template, ruin.position);
    template_piece::post_process(
        id,
        position,
        &mut piece.bb,
        &settings,
        placing,
        &mut |marker, pos, placing| match marker {
            "chest" => {
                let waterlogged = placing.level.fluid(pos).is_water();
                let chest = with(
                    state!("minecraft:chest"),
                    "waterlogged",
                    if waterlogged { "true" } else { "false" },
                );
                placing.set_block(pos, chest, UPDATE_CLIENTS);
                let tuning = &placement().ocean_ruin;
                let table = if large {
                    &tuning.big_chest
                } else {
                    &tuning.small_chest
                };
                if placing.level.block(pos).block() == block!("minecraft:chest") {
                    placing.set_loot_table(pos, table);
                }
            }
            "drowned" => {
                placing.spawn_mob(DROWNED, pos, true);
                let fill = if pos[1] > placing.level.sea_level() {
                    BlockState::AIR
                } else {
                    state!("minecraft:water")
                };
                placing.set_block(pos, fill, UPDATE_CLIENTS);
            }
            _ => {}
        },
    );
}
