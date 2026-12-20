use std::collections::{HashSet, VecDeque};
use std::sync::LazyLock;

use calcite_data::{Block, BlockState, Direction};
use calcite_random::RandomSource;

use super::Level;
use super::blocks::{Pos, UPDATE_ALL, UPDATE_CLIENTS, named, sound_event};

const MAX_DEPTH: i32 = 6;
const MAX_COUNT: i32 = 65;
const DRY_EVENT: i32 = 2009;
const DRY_PITCH_SPREAD: f32 = 0.2;
const DRY_PITCH_SCALE: f32 = 0.7;

static SPONGE: LazyLock<Block> = LazyLock::new(|| named("minecraft:sponge"));
static WET_SPONGE: LazyLock<Block> = LazyLock::new(|| named("minecraft:wet_sponge"));
static ABSORB: LazyLock<u32> = LazyLock::new(|| sound_event("minecraft:block.sponge.absorb"));
static DRIES: LazyLock<u32> = LazyLock::new(|| sound_event("minecraft:block.wet_sponge.dries"));
static WASHED_PLANTS: LazyLock<[Block; 4]> = LazyLock::new(|| {
    [
        "minecraft:kelp",
        "minecraft:kelp_plant",
        "minecraft:seagrass",
        "minecraft:tall_seagrass",
    ]
    .map(named)
});

impl Level {
    pub(in crate::world) fn sponge_placed(&mut self, state: BlockState, pos: Pos, old: BlockState) {
        if old.block() != state.block() {
            self.absorb_water(pos);
        }
    }

    pub(in crate::world) fn absorb_water(&mut self, pos: Pos) {
        if self.remove_water(pos) {
            self.set_block(pos, WET_SPONGE.default_state(), UPDATE_CLIENTS);
            self.play_sound(*ABSORB, pos, 1.0, 1.0);
        }
    }

    fn remove_water(&mut self, start: Pos) -> bool {
        let mut nodes = VecDeque::from([(start, 0)]);
        let mut visited = HashSet::new();
        let mut count = 0;
        while let Some((pos, depth)) = nodes.pop_front() {
            if !visited.insert(pos) || !self.soak(start, pos) {
                continue;
            }
            count += 1;
            if count >= MAX_COUNT {
                break;
            }
            if depth < MAX_DEPTH {
                nodes.extend(Direction::ALL.map(|direction| (direction.relative(pos), depth + 1)));
            }
        }
        count > 1
    }

    fn soak(&mut self, start: Pos, pos: Pos) -> bool {
        if pos == start {
            return true;
        }
        let state = self.block(pos);
        if !state.fluid_state().kind().is_water() {
            return false;
        }
        if self.pickup_block(pos, state, false).is_some() {
            return true;
        }
        if state.is_liquid_block() {
            self.set_block(pos, BlockState::AIR, UPDATE_ALL);
            return true;
        }
        if !WASHED_PLANTS.contains(&state.block()) {
            return false;
        }
        self.drop_resources(state, pos);
        self.set_block(pos, BlockState::AIR, UPDATE_ALL);
        true
    }

    pub(in crate::world) fn wet_sponge_placed(&mut self, pos: Pos) {
        if !self.block_flag(calcite_data::env_ids::WATER_EVAPORATES, pos) {
            return;
        }
        self.set_block(pos, SPONGE.default_state(), UPDATE_ALL);
        self.level_event(DRY_EVENT, pos, 0);
        let pitch = (1.0 + self.random.next_float() * DRY_PITCH_SPREAD) * DRY_PITCH_SCALE;
        self.play_sound(*DRIES, pos, 1.0, pitch);
    }
}
