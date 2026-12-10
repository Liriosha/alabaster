use calcite_worldgen::template::TemplateLevel;

use calcite_data::{BlockState, Direction};
use calcite_random::RandomSource;
use calcite_worldgen::feature::traits::{is_center_sturdy, is_liquid};

use crate::context::biome_mask;
use crate::definition::biome_tag;
use crate::geometry::BoundingBox;
use crate::legacy::LegacyData;
use crate::legacy::mineshaft::Shaft;
use crate::live::PerTagGeneration;
use crate::piece::{Piece, PieceData};
use crate::place::builder::{Builder, UPDATE_CLIENTS, replaceable_by_structures};
use crate::place::frame::Frame;
use crate::place::tuning::placement;
use crate::place::{Placing, SpawnedEntity};
use calcite_worldgen::state;
use calcite_worldgen::template::classes::is_falling_block;
use calcite_worldgen::template::states::with;

const BLOCKING_TAG: &str = "minecraft:mineshaft_blocking";
const SECTION_LENGTH: i32 = 5;
const CEILING_AIR_CHANCE: f32 = 0.8;
const SPIDER_COBWEB_CHANCE: f32 = 0.6;
const NEAR_COBWEB_CHANCE: f32 = 0.1;
const FAR_COBWEB_CHANCE: f32 = 0.05;
const CHEST_ODDS: i32 = 100;
const SUPPORT_TORCH_CHANCE: f32 = 0.05;
const INTERIOR_RAIL_CHANCE: f32 = 0.7;
const OPEN_RAIL_CHANCE: f32 = 0.9;
const PILLAR_REACH_DOWN: i32 = 20;
const CHAIN_REACH_UP: i32 = 50;
const STURDY_NEIGHBOURS: i32 = 2;

#[derive(Clone, Copy)]
struct Wood {
    log: BlockState,
    planks: BlockState,
    fence: BlockState,
}

fn wood(mesa: bool) -> Wood {
    if mesa {
        Wood {
            log: state!("minecraft:dark_oak_log"),
            planks: state!("minecraft:dark_oak_planks"),
            fence: state!("minecraft:dark_oak_fence"),
        }
    } else {
        Wood {
            log: state!("minecraft:oak_log"),
            planks: state!("minecraft:oak_planks"),
            fence: state!("minecraft:oak_fence"),
        }
    }
}

fn keeps(state: BlockState, wood: Wood) -> bool {
    let block = state.block();
    block == wood.planks.block()
        || block == wood.log.block()
        || block == wood.fence.block()
        || block == state!("minecraft:iron_chain").block()
}

fn normal_can_replace<L: TemplateLevel>(b: &Builder<L>, x: i32, y: i32, z: i32) -> bool {
    !keeps(b.get(x, y, z), wood(false))
}

fn mesa_can_replace<L: TemplateLevel>(b: &Builder<L>, x: i32, y: i32, z: i32) -> bool {
    !keeps(b.get(x, y, z), wood(true))
}

fn blocking() -> std::sync::Arc<calcite_worldgen::biome_manager::BiomeMask> {
    static MASK: PerTagGeneration<calcite_worldgen::biome_manager::BiomeMask> =
        PerTagGeneration::new();
    MASK.get(|| biome_mask(&biome_tag(BLOCKING_TAG)))
}

pub fn post_process<L: TemplateLevel>(piece: &mut Piece, placing: &mut Placing<L>) {
    let frame = Frame::new(piece.bb, piece.orientation);
    let PieceData::Legacy(LegacyData::Mineshaft { mesa, shaft }) = &mut piece.data else {
        panic!("{} is not a mineshaft piece", piece.kind.id());
    };
    let wood = wood(*mesa);
    let mut b = Builder::new(
        &mut *placing.level,
        &mut *placing.random,
        placing.chunk_bb,
        frame,
    );
    b.can_replace = if *mesa {
        mesa_can_replace
    } else {
        normal_can_replace
    };
    if in_invalid_location(&b) {
        return;
    }
    match shaft {
        Shaft::Corridor {
            has_rails,
            spider_corridor,
            has_placed_spider,
            sections,
        } => {
            let corridor = Corridor {
                has_rails: *has_rails,
                spider: *spider_corridor,
                sections: *sections,
            };
            corridor.place(&mut b, wood, has_placed_spider, placing.entities);
        }
        Shaft::Crossing { two_floored, .. } => crossing(&mut b, wood, *two_floored),
        Shaft::Room { entrances } => room(&mut b, entrances),
        Shaft::Stairs => stairs(&mut b),
    }
}

fn in_invalid_location<L: TemplateLevel>(b: &Builder<L>) -> bool {
    let (bb, chunk) = (&b.frame.bb, &b.chunk);
    let x0 = (bb.min_x - 1).max(chunk.min_x);
    let y0 = (bb.min_y - 1).max(chunk.min_y);
    let z0 = (bb.min_z - 1).max(chunk.min_z);
    let x1 = (bb.max_x + 1).min(chunk.max_x);
    let y1 = (bb.max_y + 1).min(chunk.max_y);
    let z1 = (bb.max_z + 1).min(chunk.max_z);
    let center = [(x0 + x1) / 2, (y0 + y1) / 2, (z0 + z1) / 2];
    if blocking().has(b.level.biome(center)) {
        return true;
    }
    let liquid = |x: i32, y: i32, z: i32| is_liquid(b.level.block([x, y, z]));
    for x in x0..=x1 {
        for z in z0..=z1 {
            if liquid(x, y0, z) || liquid(x, y1, z) {
                return true;
            }
        }
    }
    for x in x0..=x1 {
        for y in y0..=y1 {
            if liquid(x, y, z0) || liquid(x, y, z1) {
                return true;
            }
        }
    }
    for z in z0..=z1 {
        for y in y0..=y1 {
            if liquid(x0, y, z) || liquid(x1, y, z) {
                return true;
            }
        }
    }
    false
}

fn is_supporting_box<L: TemplateLevel>(b: &Builder<L>, x0: i32, x1: i32, y1: i32, z: i32) -> bool {
    (x0..=x1).all(|x| !b.get(x, y1 + 1, z).is_air())
}

fn set_planks<L: TemplateLevel>(b: &mut Builder<L>, planks: BlockState, x: i32, y: i32, z: i32) {
    if !b.is_interior(x, y, z) {
        return;
    }
    let pos = b.pos(x, y, z);
    if !b.level.block(pos).is_face_sturdy(Direction::Up) {
        b.set_block(pos, planks, UPDATE_CLIENTS);
    }
}

struct Corridor {
    has_rails: bool,
    spider: bool,
    sections: i32,
}

impl Corridor {
    fn place<L: TemplateLevel>(
        &self,
        b: &mut Builder<L>,
        wood: Wood,
        has_placed_spider: &mut bool,
        entities: &mut Vec<SpawnedEntity>,
    ) {
        let length = self.sections * SECTION_LENGTH - 1;
        let air = state!("minecraft:cave_air");
        b.fill_with([0, 0, 0], [2, 1, length], air);
        b.maybe_fill(
            CEILING_AIR_CHANCE,
            [0, 2, 0],
            [2, 2, length],
            air,
            air,
            false,
            false,
        );
        if self.spider {
            b.maybe_fill(
                SPIDER_COBWEB_CHANCE,
                [0, 0, 0],
                [2, 1, length],
                state!("minecraft:cobweb"),
                air,
                false,
                true,
            );
        }
        let loot = placement().loot.abandoned_mineshaft.as_str();
        for section in 0..self.sections {
            let z = 2 + section * SECTION_LENGTH;
            place_support(b, wood, z);
            for (chance, x, dz) in [
                (NEAR_COBWEB_CHANCE, 0, -1),
                (NEAR_COBWEB_CHANCE, 2, -1),
                (NEAR_COBWEB_CHANCE, 0, 1),
                (NEAR_COBWEB_CHANCE, 2, 1),
                (FAR_COBWEB_CHANCE, 0, -2),
                (FAR_COBWEB_CHANCE, 2, -2),
                (FAR_COBWEB_CHANCE, 0, 2),
                (FAR_COBWEB_CHANCE, 2, 2),
            ] {
                maybe_cobweb(b, chance, x, 2, z + dz);
            }
            if b.random.next_int_bounded(CHEST_ODDS) == 0 {
                chest_minecart(b, entities, [2, 0, z - 1], loot);
            }
            if b.random.next_int_bounded(CHEST_ODDS) == 0 {
                chest_minecart(b, entities, [0, 0, z + 1], loot);
            }
            if self.spider && !*has_placed_spider {
                let spawner_z = z - 1 + b.random.next_int_bounded(3);
                let pos = b.pos(1, 0, spawner_z);
                if b.chunk.is_inside(pos) && b.is_interior(1, 0, spawner_z) {
                    *has_placed_spider = true;
                    b.spawner(pos, |_| "minecraft:cave_spider");
                }
            }
        }
        for x in 0..=2 {
            for z in 0..=length {
                set_planks(b, wood.planks, x, -1, z);
            }
        }
        double_support(b, wood, 0, -1, 2);
        if self.sections > 1 {
            double_support(b, wood, 0, -1, length - 2);
        }
        if self.has_rails {
            let rail = state!("minecraft:rail[shape=north_south]");
            for z in 0..=length {
                let floor = b.get(1, -1, z);
                if !floor.is_air() && floor.is_solid_render() {
                    let chance = if b.is_interior(1, 0, z) {
                        INTERIOR_RAIL_CHANCE
                    } else {
                        OPEN_RAIL_CHANCE
                    };
                    b.maybe_place(chance, rail, 1, 0, z);
                }
            }
        }
    }
}

fn chest_minecart<L: TemplateLevel>(
    b: &mut Builder<L>,
    entities: &mut Vec<SpawnedEntity>,
    [x, y, z]: [i32; 3],
    loot: &'static str,
) {
    let pos = b.pos(x, y, z);
    if !b.chunk.is_inside(pos)
        || !b.level.block(pos).is_air()
        || b.level.block([pos[0], pos[1] - 1, pos[2]]).is_air()
    {
        return;
    }
    let shape = if b.random.next_boolean() {
        "north_south"
    } else {
        "east_west"
    };
    b.place(with(state!("minecraft:rail"), "shape", shape), x, y, z);
    let position = [
        f64::from(pos[0]) + 0.5,
        f64::from(pos[1]) + 0.5,
        f64::from(pos[2]) + 0.5,
    ];
    let minecart = SpawnedEntity::new(
        "minecraft:chest_minecart",
        position,
        Some((loot, b.random.next_long())),
    );
    entities.extend(b.level.join(minecart));
}

fn place_support<L: TemplateLevel>(b: &mut Builder<L>, wood: Wood, z: i32) {
    let (x0, y0, y1, x1) = (0, 0, 2, 2);
    if !is_supporting_box(b, x0, x1, y1, z) {
        return;
    }
    let air = state!("minecraft:cave_air");
    b.fill(
        [x0, y0, z],
        [x0, y1 - 1, z],
        with(wood.fence, "west", "true"),
        air,
        false,
    );
    b.fill(
        [x1, y0, z],
        [x1, y1 - 1, z],
        with(wood.fence, "east", "true"),
        air,
        false,
    );
    if b.random.next_int_bounded(4) == 0 {
        b.fill([x0, y1, z], [x0, y1, z], wood.planks, air, false);
        b.fill([x1, y1, z], [x1, y1, z], wood.planks, air, false);
    } else {
        b.fill([x0, y1, z], [x1, y1, z], wood.planks, air, false);
        b.maybe_place(
            SUPPORT_TORCH_CHANCE,
            state!("minecraft:wall_torch[facing=south]"),
            x0 + 1,
            y1,
            z - 1,
        );
        b.maybe_place(
            SUPPORT_TORCH_CHANCE,
            state!("minecraft:wall_torch[facing=north]"),
            x0 + 1,
            y1,
            z + 1,
        );
    }
}

fn maybe_cobweb<L: TemplateLevel>(b: &mut Builder<L>, chance: f32, x: i32, y: i32, z: i32) {
    if b.is_interior(x, y, z) && b.random.next_float() < chance && has_sturdy_neighbours(b, x, y, z)
    {
        b.place(state!("minecraft:cobweb"), x, y, z);
    }
}

fn has_sturdy_neighbours<L: TemplateLevel>(b: &Builder<L>, x: i32, y: i32, z: i32) -> bool {
    let pos = b.pos(x, y, z);
    let mut sturdy = 0;
    for direction in Direction::ALL {
        let neighbor = direction.relative(pos);
        if b.chunk.is_inside(neighbor)
            && b.level.block(neighbor).is_face_sturdy(direction.opposite())
        {
            sturdy += 1;
            if sturdy >= STURDY_NEIGHBOURS {
                return true;
            }
        }
    }
    false
}

fn double_support<L: TemplateLevel>(b: &mut Builder<L>, wood: Wood, x: i32, y: i32, z: i32) {
    if b.get(x, y, z).block() == wood.planks.block() {
        pillar_down_or_chain_up(b, wood, x, y, z);
    }
    if b.get(x + 2, y, z).block() == wood.planks.block() {
        pillar_down_or_chain_up(b, wood, x + 2, y, z);
    }
}

fn fill_between<L: TemplateLevel>(
    b: &mut Builder<L>,
    state: BlockState,
    [x, _, z]: [i32; 3],
    bottom: i32,
    top: i32,
) {
    for y in bottom..top {
        b.set_block([x, y, z], state, UPDATE_CLIENTS);
    }
}

fn pillar_down_or_chain_up<L: TemplateLevel>(
    b: &mut Builder<L>,
    wood: Wood,
    x: i32,
    y: i32,
    z: i32,
) {
    let pos = b.pos(x, y, z);
    if !b.chunk.is_inside(pos) {
        return;
    }
    let world_y = pos[1];
    let (mut check_below, mut check_above) = (true, true);
    let mut distance = 1;
    while check_below || check_above {
        if check_below {
            let below_pos = [pos[0], world_y - distance, pos[2]];
            let below = b.level.block(below_pos);
            let empty = replaceable_by_structures(below)
                && below.block() != state!("minecraft:lava").block();
            if !empty && below.is_face_sturdy(Direction::Up) {
                fill_between(b, wood.log, below_pos, world_y - distance + 1, world_y);
                return;
            }
            check_below =
                distance <= PILLAR_REACH_DOWN && empty && below_pos[1] > b.level.min_y() + 1;
        }
        if check_above {
            let above_pos = [pos[0], world_y + distance, pos[2]];
            let above = b.level.block(above_pos);
            let empty = replaceable_by_structures(above);
            if !empty
                && is_center_sturdy(above, Direction::Down)
                && !is_falling_block(above.block())
            {
                b.set_block([pos[0], world_y + 1, pos[2]], wood.fence, UPDATE_CLIENTS);
                fill_between(
                    b,
                    state!("minecraft:iron_chain"),
                    above_pos,
                    world_y + 2,
                    world_y + distance,
                );
                return;
            }
            check_above = distance <= CHAIN_REACH_UP && empty && above_pos[1] < b.level.max_y();
        }
        distance += 1;
    }
}

fn crossing<L: TemplateLevel>(b: &mut Builder<L>, wood: Wood, two_floored: bool) {
    let bb = b.frame.bb;
    let air = state!("minecraft:cave_air");
    if two_floored {
        b.fill_with(
            [bb.min_x + 1, bb.min_y, bb.min_z],
            [bb.max_x - 1, bb.min_y + 2, bb.max_z],
            air,
        );
        b.fill_with(
            [bb.min_x, bb.min_y, bb.min_z + 1],
            [bb.max_x, bb.min_y + 2, bb.max_z - 1],
            air,
        );
        b.fill_with(
            [bb.min_x + 1, bb.max_y - 2, bb.min_z],
            [bb.max_x - 1, bb.max_y, bb.max_z],
            air,
        );
        b.fill_with(
            [bb.min_x, bb.max_y - 2, bb.min_z + 1],
            [bb.max_x, bb.max_y, bb.max_z - 1],
            air,
        );
        b.fill_with(
            [bb.min_x + 1, bb.min_y + 3, bb.min_z + 1],
            [bb.max_x - 1, bb.min_y + 3, bb.max_z - 1],
            air,
        );
    } else {
        b.fill_with(
            [bb.min_x + 1, bb.min_y, bb.min_z],
            [bb.max_x - 1, bb.max_y, bb.max_z],
            air,
        );
        b.fill_with(
            [bb.min_x, bb.min_y, bb.min_z + 1],
            [bb.max_x, bb.max_y, bb.max_z - 1],
            air,
        );
    }
    for [x, z] in [
        [bb.min_x + 1, bb.min_z + 1],
        [bb.min_x + 1, bb.max_z - 1],
        [bb.max_x - 1, bb.min_z + 1],
        [bb.max_x - 1, bb.max_z - 1],
    ] {
        if !b.get(x, bb.max_y + 1, z).is_air() {
            b.fill([x, bb.min_y, z], [x, bb.max_y, z], wood.planks, air, false);
        }
    }
    for x in bb.min_x..=bb.max_x {
        for z in bb.min_z..=bb.max_z {
            set_planks(b, wood.planks, x, bb.min_y - 1, z);
        }
    }
}

fn room<L: TemplateLevel>(b: &mut Builder<L>, entrances: &[BoundingBox]) {
    let bb = b.frame.bb;
    let air = state!("minecraft:cave_air");
    b.fill_with(
        [bb.min_x, bb.min_y + 1, bb.min_z],
        [bb.max_x, (bb.min_y + 3).min(bb.max_y), bb.max_z],
        air,
    );
    for entrance in entrances {
        b.fill_with(
            [entrance.min_x, entrance.max_y - 2, entrance.min_z],
            [entrance.max_x, entrance.max_y, entrance.max_z],
            air,
        );
    }
    b.upper_half_sphere(
        [bb.min_x, bb.min_y + 4, bb.min_z],
        [bb.max_x, bb.max_y, bb.max_z],
        air,
        false,
    );
}

fn stairs<L: TemplateLevel>(b: &mut Builder<L>) {
    let air = state!("minecraft:cave_air");
    b.fill_with([0, 5, 0], [2, 7, 1], air);
    b.fill_with([0, 0, 7], [2, 2, 8], air);
    for i in 0..5 {
        let low = 5 - i - i32::from(i < 4);
        b.fill_with([0, low, 2 + i], [2, 7 - i, 2 + i], air);
    }
}
