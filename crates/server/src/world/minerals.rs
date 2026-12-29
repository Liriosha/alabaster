use std::sync::LazyLock;

use calcite_data::{Block, BlockState, Direction, StepRule};
use calcite_random::RandomSource;

use super::Level;
use super::blocks::{Pos, UPDATE_ALL, named};
use super::interaction::{facing, is_true, light_ore, with, with_bool};

const LIT: &str = "lit";
const FACING: &str = "facing";
const WATERLOGGED: &str = "waterlogged";
const GROWTH_CHANCE: i32 = 5;

static WATER: LazyLock<Block> = LazyLock::new(|| named("minecraft:water"));
static STAGES: LazyLock<[Block; 4]> = LazyLock::new(|| {
    [
        named("minecraft:small_amethyst_bud"),
        named("minecraft:medium_amethyst_bud"),
        named("minecraft:large_amethyst_bud"),
        named("minecraft:amethyst_cluster"),
    ]
});

impl Level {
    pub fn step_on_redstone_ore(&mut self, pos: Pos) {
        let state = self.block(pos);
        if state.block().step_rule() == StepRule::RedstoneOre {
            light_ore(self, state, pos);
        }
    }

    pub(in crate::world) fn redstone_ore_random_tick(&mut self, state: BlockState, pos: Pos) {
        if is_true(state, LIT) {
            self.set_block(pos, with_bool(state, LIT, false), UPDATE_ALL);
        }
    }

    pub(in crate::world) fn budding_amethyst_random_tick(&mut self, pos: Pos) {
        if self.random.next_int_bounded(GROWTH_CHANCE) != 0 {
            return;
        }
        let direction =
            Direction::ALL[self.random.next_int_bounded(Direction::ALL.len() as i32) as usize];
        let grow_pos = direction.relative(pos);
        let relative = self.block(grow_pos);
        let Some(stage) = next_stage(relative, direction) else {
            return;
        };
        let grown = with(stage.default_state(), FACING, direction.name());
        self.set_block(
            grow_pos,
            with_bool(grown, WATERLOGGED, relative.fluid().is_water_source()),
            UPDATE_ALL,
        );
    }
}

fn next_stage(relative: BlockState, direction: Direction) -> Option<Block> {
    let stages = &*STAGES;
    if relative.is_air() || relative.block() == *WATER && relative.fluid_state().is_full() {
        return Some(stages[0]);
    }
    let index = stages[..3]
        .iter()
        .position(|stage| relative.block() == *stage)?;
    (facing(relative) == Some(direction)).then_some(stages[index + 1])
}
