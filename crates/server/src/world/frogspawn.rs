use std::sync::LazyLock;

use calcite_data::{Block, BlockState};
use calcite_random::RandomSource;
use calcite_worldgen::feature::survive::can_survive;

use super::Level;
use super::blocks::{Pos, UPDATE_LIMIT, named, sound_event};

const MIN_HATCH_DELAY: i32 = 3600;
const MAX_HATCH_DELAY: i32 = 12000;

static FROGSPAWN: LazyLock<Block> = LazyLock::new(|| named("minecraft:frogspawn"));
static HATCH: LazyLock<u32> = LazyLock::new(|| sound_event("minecraft:block.frogspawn.hatch"));

pub(in crate::world) fn is_frogspawn(block: Block) -> bool {
    block == *FROGSPAWN
}

impl Level {
    pub(in crate::world) fn frogspawn_placed(&mut self, state: BlockState, pos: Pos) {
        let delay = self
            .random
            .next_int_in_range(MIN_HATCH_DELAY, MAX_HATCH_DELAY);
        self.schedule_tick(pos, state.block(), delay);
    }

    pub(in crate::world) fn frogspawn_tick(&mut self, state: BlockState, pos: Pos) {
        let hatches = can_survive(state, self, pos);
        self.destroy_block(pos, false, UPDATE_LIMIT);
        if hatches {
            self.play_sound(*HATCH, pos, 1.0, 1.0);
            self.spawn_tadpoles(pos);
        }
    }
}
