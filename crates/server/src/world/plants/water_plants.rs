use std::sync::LazyLock;

use calcite_data::{Block, BlockState, Direction, tags};
use calcite_random::RandomSource;
use calcite_worldgen::feature::LevelReader;
use calcite_worldgen::feature::survive::can_survive;

use super::super::Level;
use super::super::blocks::{Pos, UPDATE_ALL, UPDATE_CLIENTS, named};
use super::super::interaction::with;
use super::{HORIZONTAL, known};

const ATTEMPTS: i32 = 128;
const ATTEMPTS_PER_STEP: i32 = 16;
const CORAL_ODDS: i32 = 4;
const SEAGRASS_ODDS: i32 = 10;
const FACING_TRIES: usize = 4;
const FACING: &str = "facing";
const HALF: &str = "half";
const BLOCK_REGISTRY: &str = "minecraft:block";
const BIOME_REGISTRY: &str = "minecraft:worldgen/biome";
const CORAL_BIOMES: &str = "minecraft:produces_corals_from_bonemeal";
const WALL_CORALS: &str = "minecraft:wall_corals";
const UNDERWATER_BONEMEALS: &str = "minecraft:underwater_bonemeals";

static SEAGRASS: LazyLock<Block> = LazyLock::new(|| named("minecraft:seagrass"));
static TALL_SEAGRASS: LazyLock<Block> = LazyLock::new(|| named("minecraft:tall_seagrass"));

fn is_full_water(state: BlockState) -> bool {
    state.block() == known().water && state.fluid_state().is_full()
}

fn random_tagged(tag: &str, random: &mut impl RandomSource) -> Option<BlockState> {
    let members = tags()
        .get(BLOCK_REGISTRY, tag)
        .map(<[u32]>::to_vec)
        .unwrap_or_default();
    if members.is_empty() {
        return None;
    }
    let id = members[random.next_int_bounded(members.len() as i32) as usize];
    Block::from_id(u16::try_from(id).ok()?).map(Block::default_state)
}

fn is_wall_coral(state: BlockState) -> bool {
    tags()
        .get(BLOCK_REGISTRY, WALL_CORALS)
        .is_some_and(|members| members.contains(&u32::from(state.block().id())))
        && state.block().property(FACING).is_some()
}

impl Level {
    pub fn fertilize_water(&mut self, pos: Pos, clicked: Option<Direction>) -> bool {
        if !self.grow_water_plant(pos, clicked) {
            return false;
        }
        self.level_event(
            super::bonemeal::GROWTH_EVENT,
            pos,
            super::bonemeal::GROWTH_PARTICLES,
        );
        true
    }

    pub(in crate::world) fn grow_water_plant(
        &mut self,
        pos: Pos,
        clicked: Option<Direction>,
    ) -> bool {
        if !is_full_water(self.block(pos)) {
            return false;
        }
        'attempts: for attempt in 0..ATTEMPTS {
            let mut test = pos;
            for _ in 0..attempt / ATTEMPTS_PER_STEP {
                let dx = self.random.next_int_bounded(3) - 1;
                let dy =
                    (self.random.next_int_bounded(3) - 1) * self.random.next_int_bounded(3) / 2;
                let dz = self.random.next_int_bounded(3) - 1;
                test = [test[0] + dx, test[1] + dy, test[2] + dz];
                if self.collision_shape_full_block(self.block(test), test) {
                    continue 'attempts;
                }
            }
            let grown = self.water_plant_at(test, attempt, clicked);
            self.place_water_plant(grown, test);
        }
        true
    }

    fn water_plant_at(
        &mut self,
        test: Pos,
        attempt: i32,
        clicked: Option<Direction>,
    ) -> BlockState {
        let mut grown = SEAGRASS.default_state();
        let biome = self.biome_id(test);
        let corals = biome.is_some_and(|biome| {
            tags()
                .get(BIOME_REGISTRY, CORAL_BIOMES)
                .is_some_and(|members| members.contains(&biome))
        });
        if corals {
            match clicked.filter(|face| attempt == 0 && face.is_horizontal()) {
                Some(face) => {
                    grown = random_tagged(WALL_CORALS, &mut self.random).unwrap_or(grown);
                    if grown.block().property(FACING).is_some() {
                        grown = with(grown, FACING, face.name());
                    }
                }
                None if self.random.next_int_bounded(CORAL_ODDS) == 0 => {
                    grown = random_tagged(UNDERWATER_BONEMEALS, &mut self.random).unwrap_or(grown);
                }
                None => {}
            }
        }
        if is_wall_coral(grown) {
            let mut tries = 0;
            while !can_survive(grown, self, test) && tries < FACING_TRIES {
                let face =
                    HORIZONTAL[self.random.next_int_bounded(HORIZONTAL.len() as i32) as usize];
                grown = with(grown, FACING, face.name());
                tries += 1;
            }
        }
        grown
    }

    fn place_water_plant(&mut self, grown: BlockState, test: Pos) {
        if !can_survive(grown, self, test) {
            return;
        }
        let current = self.block(test);
        if is_full_water(current) {
            self.set_block(test, grown, UPDATE_ALL);
        } else if current.block() == *SEAGRASS
            && self.seagrass_can_grow(test)
            && self.random.next_int_bounded(SEAGRASS_ODDS) == 0
        {
            self.grow_seagrass(test);
        }
    }

    pub(super) fn seagrass_can_grow(&self, [x, y, z]: Pos) -> bool {
        self.block([x, y + 1, z]).block() == known().water
    }

    pub(super) fn grow_seagrass(&mut self, [x, y, z]: Pos) {
        let lower = TALL_SEAGRASS.default_state();
        self.set_block([x, y, z], lower, UPDATE_CLIENTS);
        self.set_block([x, y + 1, z], with(lower, HALF, "upper"), UPDATE_CLIENTS);
    }
}
