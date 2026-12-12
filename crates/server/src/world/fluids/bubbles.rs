use std::sync::LazyLock;

use calcite_data::{Block, BlockState, Direction};

use super::super::Level;
use super::super::blocks::{Pos, UPDATE_CLIENTS, named};
use super::super::interaction::with_bool;

const DRAG: &str = "drag";

static BUBBLE_COLUMN: LazyLock<Block> = LazyLock::new(|| named("minecraft:bubble_column"));
static WATER_BLOCK: LazyLock<Block> = LazyLock::new(|| named("minecraft:water"));

impl Level {
    pub(in crate::world) fn bubble_column_tick(&mut self, state: BlockState, pos: Pos) {
        let below = self.block(Direction::Down.relative(pos));
        self.update_bubble_column_with(pos, state, below);
    }

    pub(super) fn update_bubble_column(&mut self, occupy_at: Pos, below: BlockState) {
        let occupy = self.block(occupy_at);
        self.update_bubble_column_with(occupy_at, occupy, below);
    }

    fn update_bubble_column_with(&mut self, occupy_at: Pos, occupy: BlockState, below: BlockState) {
        if !can_occupy(occupy) {
            return;
        }
        let column = column_state(below, occupy);
        self.set_block(occupy_at, column, UPDATE_CLIENTS);
        let mut pos = Direction::Up.relative(occupy_at);
        while can_occupy(self.block(pos)) {
            if !self.set_block(pos, column, UPDATE_CLIENTS) {
                return;
            }
            pos = Direction::Up.relative(pos);
        }
    }
}

fn can_occupy(state: BlockState) -> bool {
    if state.block() == *BUBBLE_COLUMN {
        return true;
    }
    let fluid = state.fluid_state();
    fluid.kind().bubble_column_can_occupy()
        && state.is_liquid_block()
        && fluid.is_source()
        && fluid.is_full()
}

fn column_state(below: BlockState, occupy: BlockState) -> BlockState {
    let block = below.block();
    if block == *BUBBLE_COLUMN {
        below
    } else if block.enables_bubble_column_push_up() {
        with_bool(BUBBLE_COLUMN.default_state(), DRAG, false)
    } else if block.enables_bubble_column_drag_down() {
        with_bool(BUBBLE_COLUMN.default_state(), DRAG, true)
    } else if occupy.block() == *BUBBLE_COLUMN {
        WATER_BLOCK.default_state()
    } else {
        occupy
    }
}
