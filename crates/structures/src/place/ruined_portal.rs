use calcite_worldgen::template::TemplateLevel;
use std::sync::LazyLock;

use calcite_data::BlockState;
use calcite_random::RandomSource;
use calcite_worldgen::HeightmapKind;
use calcite_worldgen::tags::BlockTag;

use crate::definition::PortalPlacement;
use crate::geometry::{BoundingBox, random_horizontal, template_box};
use crate::legacy::LegacyData;
use crate::legacy::ruined_portal::PortalProperties;
use crate::piece::{Piece, PieceData};
use crate::place::tuning::placement;
use crate::place::{Placing, template_piece};
use calcite_worldgen::feature::defs::{BlockId, BlockSet, RuleTestDef, TagId};
use calcite_worldgen::template::classes::is_collision_face_full;
use calcite_worldgen::template::processor::rules::{Modifier, PosTest, Rule};
use calcite_worldgen::template::processor::{
    Processor, ignore_structure_blocks, ignore_structure_blocks_and_air,
};
use calcite_worldgen::template::states::with;
use calcite_worldgen::template::{PlaceSettings, template};
use calcite_worldgen::{block, state};

const UPDATE_ALL: u32 = 3;

static CANNOT_REPLACE: LazyLock<BlockTag> =
    LazyLock::new(|| BlockTag::load("minecraft:features_cannot_replace"));
static PROTECTED: LazyLock<Processor> = LazyLock::new(|| {
    Processor::Protected(BlockSet {
        tag: Some(TagId::named("minecraft:features_cannot_replace")),
        blocks: &[],
    })
});
static LAVA_SUBMERGED: Processor = Processor::LavaSubmerged;
static BLACKSTONE: Processor = Processor::Blackstone;

fn replace(input: RuleTestDef, output: BlockState) -> Rule {
    Rule {
        input,
        location: RuleTestDef::AlwaysTrue,
        position: PosTest::Always,
        output,
        modifier: Modifier::Passthrough,
    }
}

fn rules(placement_kind: PortalPlacement, properties: &PortalProperties) -> Processor {
    let tuning = &placement().ruined_portal;
    let lava = block!("minecraft:lava");
    let magma = state!("minecraft:magma_block");
    let lava_rule = if placement_kind == PortalPlacement::OnOceanFloor {
        replace(RuleTestDef::Block(BlockId(lava)), magma)
    } else if properties.cold {
        replace(
            RuleTestDef::Block(BlockId(lava)),
            state!("minecraft:netherrack"),
        )
    } else {
        replace(
            RuleTestDef::RandomBlock(BlockId(lava), tuning.lava_to_magma),
            magma,
        )
    };
    let mut rules = vec![
        replace(
            RuleTestDef::RandomBlock(BlockId(block!("minecraft:gold_block")), tuning.gold_to_air),
            BlockState::AIR,
        ),
        lava_rule,
    ];
    if !properties.cold {
        rules.push(replace(
            RuleTestDef::RandomBlock(
                BlockId(block!("minecraft:netherrack")),
                tuning.netherrack_to_magma,
            ),
            magma,
        ));
    }
    Processor::Rule(rules)
}

struct Portal<'p> {
    placement: PortalPlacement,
    properties: &'p PortalProperties,
    bb: BoundingBox,
}

impl Portal<'_> {
    fn can_replace(&self, state: BlockState) -> bool {
        let kind = state.block();
        kind != block!("minecraft:air")
            && kind != block!("minecraft:obsidian")
            && !CANNOT_REPLACE.contains(kind)
            && (self.placement == PortalPlacement::InNether || kind != block!("minecraft:lava"))
    }

    fn place_netherrack_or_magma<L: TemplateLevel>(&self, placing: &mut Placing<L>, pos: [i32; 3]) {
        if !self.can_replace(placing.level.block(pos)) {
            return;
        }
        let magma = !self.properties.cold
            && placing.random.next_float() < placement().ruined_portal.netherrack_to_magma;
        let state = if magma {
            state!("minecraft:magma_block")
        } else {
            state!("minecraft:netherrack")
        };
        placing.set_block(pos, state, UPDATE_ALL);
    }

    fn drip_column<L: TemplateLevel>(&self, placing: &mut Placing<L>, [x, mut y, z]: [i32; 3]) {
        self.place_netherrack_or_magma(placing, [x, y, z]);
        let mut remaining = placement().ruined_portal.drip_length;
        while remaining > 0 && placing.random.next_float() < placement().ruined_portal.drip_chance {
            y -= 1;
            remaining -= 1;
            self.place_netherrack_or_magma(placing, [x, y, z]);
        }
    }

    fn leaves_above<L: TemplateLevel>(&self, placing: &mut Placing<L>, [x, y, z]: [i32; 3]) {
        if placing.random.next_float() < placement().ruined_portal.leaves_chance
            && placing.level.block([x, y, z]).block() == block!("minecraft:netherrack")
            && placing.level.block([x, y + 1, z]).is_air()
        {
            placing.set_block(
                [x, y + 1, z],
                state!("minecraft:jungle_leaves[persistent=true]"),
                UPDATE_ALL,
            );
        }
    }

    fn vines<L: TemplateLevel>(&self, placing: &mut Placing<L>, pos: [i32; 3]) {
        let state = placing.level.block(pos);
        if state.is_air() || state.block() == block!("minecraft:vine") {
            return;
        }
        let direction = random_horizontal(placing.random);
        let neighbor = direction.relative(pos);
        if placing.level.block(neighbor).is_air() && is_collision_face_full(state, direction) {
            let vine = with(
                state!("minecraft:vine"),
                direction.opposite().name(),
                "true",
            );
            placing.set_block(neighbor, vine, UPDATE_ALL);
        }
    }

    fn spread_netherrack<L: TemplateLevel>(&self, placing: &mut Placing<L>) {
        let tuning = &placement().ruined_portal;
        let follow_surface = matches!(
            self.placement,
            PortalPlacement::OnLandSurface | PortalPlacement::OnOceanFloor
        );
        let heightmap = if self.placement == PortalPlacement::OnOceanFloor {
            HeightmapKind::OceanFloorWg
        } else {
            HeightmapKind::WorldSurfaceWg
        };
        let [center_x, _, center_z] = self.bb.center();
        let chances = &tuning.netherrack_by_distance;
        let max_distance = chances.len() as i32;
        let average_width = (self.bb.x_span() + self.bb.z_span()) / 2;
        let adjustment = placing
            .random
            .next_int_bounded((8 - average_width / 2).max(1));
        for x in center_x - max_distance..=center_x + max_distance {
            for z in center_z - max_distance..=center_z + max_distance {
                let distance = ((x - center_x).abs() + (z - center_z).abs() + adjustment).max(0);
                if distance >= max_distance
                    || placing.random.next_double() >= f64::from(chances[distance as usize])
                {
                    continue;
                }
                let surface = placing.level.height(heightmap, x, z) - 1;
                let y = if follow_surface {
                    surface
                } else {
                    self.bb.min_y.min(surface)
                };
                if (y - self.bb.min_y).abs() <= tuning.max_y_difference
                    && self.can_replace(placing.level.block([x, y, z]))
                {
                    self.place_netherrack_or_magma(placing, [x, y, z]);
                    if self.properties.overgrown {
                        self.leaves_above(placing, [x, y, z]);
                    }
                    self.drip_column(placing, [x, y - 1, z]);
                }
            }
        }
    }
}

pub fn post_process<L: TemplateLevel>(piece: &mut Piece, placing: &mut Placing<L>) {
    let PieceData::Template(portal) = &piece.data else {
        return;
    };
    let LegacyData::RuinedPortal {
        placement: placement_kind,
        properties,
    } = &portal.extra
    else {
        panic!("ruined portal pieces keep their placement and properties");
    };
    let size = template(portal.template).size;
    let bb = template_box(
        portal.position,
        portal.rotation,
        portal.pivot,
        portal.mirror,
        size,
    );
    if !placing.chunk_bb.is_inside(bb.center()) {
        return;
    }
    placing.chunk_bb.encapsulate(&bb);
    let rules = rules(*placement_kind, properties);
    let age = Processor::BlockAge {
        mossiness: properties.mossiness,
    };
    let ignore = if properties.air_pocket {
        ignore_structure_blocks()
    } else {
        ignore_structure_blocks_and_air()
    };
    let mut processors = vec![ignore, &rules, &age, &PROTECTED, &LAVA_SUBMERGED];
    if properties.replace_with_blackstone {
        processors.push(&BLACKSTONE);
    }
    let settings = PlaceSettings {
        mirror: portal.mirror,
        rotation: portal.rotation,
        pivot: portal.pivot,
        ignore_entities: false,
        bounding_box: Some(placing.chunk_bb),
        apply_waterlogging: true,
        known_shape: false,
        finalize_entities: false,
        processors,
    };
    template_piece::post_process(
        portal.template,
        portal.position,
        &mut piece.bb,
        &settings,
        placing,
        &mut |_, _, _| {},
    );
    let portal = Portal {
        placement: *placement_kind,
        properties,
        bb: piece.bb,
    };
    portal.spread_netherrack(placing);
    for x in portal.bb.min_x + 1..portal.bb.max_x {
        for z in portal.bb.min_z + 1..portal.bb.max_z {
            let pos = [x, portal.bb.min_y, z];
            if placing.level.block(pos).block() == block!("minecraft:netherrack") {
                portal.drip_column(placing, [x, pos[1] - 1, z]);
            }
        }
    }
    if properties.vines || properties.overgrown {
        for z in portal.bb.min_z..=portal.bb.max_z {
            for y in portal.bb.min_y..=portal.bb.max_y {
                for x in portal.bb.min_x..=portal.bb.max_x {
                    if properties.vines {
                        portal.vines(placing, [x, y, z]);
                    }
                    if properties.overgrown {
                        portal.leaves_above(placing, [x, y, z]);
                    }
                }
            }
        }
    }
}
