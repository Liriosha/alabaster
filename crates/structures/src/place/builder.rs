use calcite_data::{BlockState, Direction};
use calcite_random::RandomSource;
use calcite_worldgen::HeightmapKind;
use calcite_worldgen::feature::traits::is_liquid;
use calcite_worldgen::feature::{LevelReader, PosKind};
use calcite_worldgen::seeding::AnyRandom;
use calcite_worldgen::template::TemplateLevel;

use crate::geometry::{BoundingBox, HORIZONTAL};
use crate::place::frame::Frame;
use crate::place::tuning::placement;
use calcite_worldgen::template::states::{mirror, rotate, with};
use calcite_worldgen::{block, state};

pub const UPDATE_CLIENTS: u32 = 2;
pub const UPDATE_ALL: u32 = 3;
const IMMEDIATE: i32 = 0;

pub trait BlockSelector {
    fn next(
        &mut self,
        random: &mut impl RandomSource,
        x: i32,
        y: i32,
        z: i32,
        edge: bool,
    ) -> BlockState;
}

pub struct Builder<'w, L: TemplateLevel> {
    pub level: &'w mut L,
    pub random: &'w mut L::Random,
    pub chunk: BoundingBox,
    pub frame: Frame,
    pub can_replace: fn(&Builder<L>, i32, i32, i32) -> bool,
}

fn always<L: TemplateLevel>(_: &Builder<L>, _: i32, _: i32, _: i32) -> bool {
    true
}

impl<'w, L: TemplateLevel> Builder<'w, L> {
    pub fn new(
        level: &'w mut L,
        random: &'w mut L::Random,
        chunk: BoundingBox,
        frame: Frame,
    ) -> Builder<'w, L> {
        Builder {
            level,
            random,
            chunk,
            frame,
            can_replace: always::<L>,
        }
    }

    pub fn level_random<T>(&mut self, draw: impl FnOnce(&mut AnyRandom) -> T) -> T {
        self.level.with_level_random(self.random, draw)
    }

    pub fn set_block(&mut self, pos: [i32; 3], state: BlockState, flags: u32) {
        self.level.set_block(self.random, pos, state, flags);
    }

    pub fn spawner(&mut self, pos: [i32; 3], entity: fn(&mut L::Random) -> &'static str) {
        self.set_block(pos, state!("minecraft:spawner"), UPDATE_CLIENTS);
        self.level.set_spawner_entity(self.random, pos, entity);
    }

    pub fn pos(&self, x: i32, y: i32, z: i32) -> [i32; 3] {
        self.frame.world_pos(x, y, z)
    }

    pub fn place(&mut self, state: BlockState, x: i32, y: i32, z: i32) {
        let pos = self.pos(x, y, z);
        if !self.chunk.is_inside(pos) || !(self.can_replace)(self, x, y, z) {
            return;
        }
        let state = rotate(mirror(state, self.frame.mirror), self.frame.rotation);
        self.set_block(pos, state, UPDATE_CLIENTS);
        let fluid = self.level.fluid(pos);
        if !fluid.is_empty() {
            self.level.schedule_fluid_tick(pos, fluid.kind, IMMEDIATE);
        }
        if placement().shape_check_blocks.contains(&state.block()) {
            self.level.mark_for_post_processing(pos, PosKind::Mutable);
        }
    }

    pub fn get(&self, x: i32, y: i32, z: i32) -> BlockState {
        let pos = self.pos(x, y, z);
        if self.chunk.is_inside(pos) {
            self.level.block(pos)
        } else {
            BlockState::AIR
        }
    }

    pub fn is_interior(&self, x: i32, y: i32, z: i32) -> bool {
        let pos = self.pos(x, y + 1, z);
        self.chunk.is_inside(pos)
            && pos[1]
                < self
                    .level
                    .height(HeightmapKind::OceanFloorWg, pos[0], pos[2])
    }

    pub fn air_box(&mut self, [x0, y0, z0]: [i32; 3], [x1, y1, z1]: [i32; 3]) {
        for y in y0..=y1 {
            for x in x0..=x1 {
                for z in z0..=z1 {
                    self.place(BlockState::AIR, x, y, z);
                }
            }
        }
    }

    pub fn fill(
        &mut self,
        [x0, y0, z0]: [i32; 3],
        [x1, y1, z1]: [i32; 3],
        edge: BlockState,
        fill: BlockState,
        skip_air: bool,
    ) {
        for y in y0..=y1 {
            for x in x0..=x1 {
                for z in z0..=z1 {
                    if skip_air && self.get(x, y, z).is_air() {
                        continue;
                    }
                    let inside = y != y0 && y != y1 && x != x0 && x != x1 && z != z0 && z != z1;
                    self.place(if inside { fill } else { edge }, x, y, z);
                }
            }
        }
    }

    pub fn fill_with(&mut self, from: [i32; 3], to: [i32; 3], state: BlockState) {
        self.fill(from, to, state, state, false);
    }

    pub fn select(
        &mut self,
        [x0, y0, z0]: [i32; 3],
        [x1, y1, z1]: [i32; 3],
        skip_air: bool,
        selector: &mut impl BlockSelector,
    ) {
        for y in y0..=y1 {
            for x in x0..=x1 {
                for z in z0..=z1 {
                    if skip_air && self.get(x, y, z).is_air() {
                        continue;
                    }
                    let edge = y == y0 || y == y1 || x == x0 || x == x1 || z == z0 || z == z1;
                    let state = selector.next(&mut *self.random, x, y, z, edge);
                    self.place(state, x, y, z);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn maybe_fill(
        &mut self,
        probability: f32,
        [x0, y0, z0]: [i32; 3],
        [x1, y1, z1]: [i32; 3],
        edge: BlockState,
        fill: BlockState,
        skip_air: bool,
        has_to_be_inside: bool,
    ) {
        for y in y0..=y1 {
            for x in x0..=x1 {
                for z in z0..=z1 {
                    if self.random.next_float() > probability
                        || (skip_air && self.get(x, y, z).is_air())
                        || (has_to_be_inside && !self.is_interior(x, y, z))
                    {
                        continue;
                    }
                    let inside = y != y0 && y != y1 && x != x0 && x != x1 && z != z0 && z != z1;
                    self.place(if inside { fill } else { edge }, x, y, z);
                }
            }
        }
    }

    pub fn maybe_place(&mut self, probability: f32, state: BlockState, x: i32, y: i32, z: i32) {
        if self.random.next_float() < probability {
            self.place(state, x, y, z);
        }
    }

    pub fn upper_half_sphere(
        &mut self,
        [x0, y0, z0]: [i32; 3],
        [x1, y1, z1]: [i32; 3],
        fill: BlockState,
        skip_air: bool,
    ) {
        let diag_x = (x1 - x0 + 1) as f32;
        let diag_y = (y1 - y0 + 1) as f32;
        let diag_z = (z1 - z0 + 1) as f32;
        let cx = x0 as f32 + diag_x / 2.0;
        let cz = z0 as f32 + diag_z / 2.0;
        for y in y0..=y1 {
            let dy = (y - y0) as f32 / diag_y;
            for x in x0..=x1 {
                let dx = (x as f32 - cx) / (diag_x * 0.5);
                for z in z0..=z1 {
                    let dz = (z as f32 - cz) / (diag_z * 0.5);
                    if skip_air && self.get(x, y, z).is_air() {
                        continue;
                    }
                    if dx * dx + dy * dy + dz * dz <= 1.05 {
                        self.place(fill, x, y, z);
                    }
                }
            }
        }
    }

    pub fn fill_column_down(&mut self, state: BlockState, x: i32, y: i32, z: i32) {
        let mut pos = self.pos(x, y, z);
        if !self.chunk.is_inside(pos) {
            return;
        }
        while replaceable_by_structures(self.level.block(pos)) && pos[1] > self.level.min_y() + 1 {
            self.set_block(pos, state, UPDATE_CLIENTS);
            pos[1] -= 1;
        }
    }

    pub fn chest(&mut self, x: i32, y: i32, z: i32, loot_table: &'static str) -> bool {
        let pos = self.pos(x, y, z);
        self.chest_at(pos, loot_table, None)
    }

    pub fn chest_at(
        &mut self,
        pos: [i32; 3],
        loot_table: &'static str,
        state: Option<BlockState>,
    ) -> bool {
        create_chest(self.level, self.random, self.chunk, pos, loot_table, state)
    }

    pub fn set_loot_table(&mut self, pos: [i32; 3], loot_table: &'static str) {
        set_loot_table(self.level, self.random, pos, loot_table);
    }

    pub fn dispenser(
        &mut self,
        x: i32,
        y: i32,
        z: i32,
        facing: Direction,
        loot_table: &'static str,
    ) -> bool {
        let pos = self.pos(x, y, z);
        let dispenser = state!("minecraft:dispenser");
        if !self.chunk.is_inside(pos) || self.level.block(pos).block() == dispenser.block() {
            return false;
        }
        self.place(with(dispenser, "facing", facing.name()), x, y, z);
        self.set_loot_table(pos, loot_table);
        true
    }
}

pub fn create_chest<L: TemplateLevel>(
    level: &mut L,
    random: &mut L::Random,
    chunk: BoundingBox,
    pos: [i32; 3],
    loot_table: &'static str,
    state: Option<BlockState>,
) -> bool {
    if !chunk.is_inside(pos) || level.block(pos).block() == block!("minecraft:chest") {
        return false;
    }
    let state = state.unwrap_or_else(|| reorient(&*level, pos, state!("minecraft:chest")));
    level.set_block(random, pos, state, UPDATE_CLIENTS);
    set_loot_table(level, random, pos, loot_table);
    true
}

pub fn set_loot_table<L: TemplateLevel>(
    level: &mut L,
    random: &mut L::Random,
    pos: [i32; 3],
    loot_table: &'static str,
) {
    level.set_loot_table(pos, loot_table, &mut || random.next_long());
}

pub fn replaceable_by_structures(state: BlockState) -> bool {
    state.is_air()
        || is_liquid(state)
        || placement()
            .replaceable_by_structures
            .contains(&state.block())
}

pub fn reorient(level: &impl LevelReader, pos: [i32; 3], state: BlockState) -> BlockState {
    let chest = block!("minecraft:chest");
    let mut solid_neighbor = None;
    for direction in HORIZONTAL {
        let neighbor = level.block(direction.relative(pos));
        if neighbor.block() == chest {
            return state;
        }
        if neighbor.is_solid_render() {
            if solid_neighbor.is_some() {
                solid_neighbor = None;
                break;
            }
            solid_neighbor = Some(direction);
        }
    }
    if let Some(direction) = solid_neighbor {
        return with(state, "facing", direction.opposite().name());
    }
    let mut lock = facing_of(state);
    let solid = |direction: Direction| level.block(direction.relative(pos)).is_solid_render();
    if solid(lock) {
        lock = lock.opposite();
    }
    if solid(lock) {
        lock = lock.clockwise();
    }
    if solid(lock) {
        lock = lock.opposite();
    }
    with(state, "facing", lock.name())
}

pub fn facing_of(state: BlockState) -> Direction {
    let property = state
        .block()
        .property("facing")
        .expect("the block has a facing");
    let value = state.value(property).expect("the state has a facing");
    Direction::from_name(property.values()[value]).expect("facing values are directions")
}
