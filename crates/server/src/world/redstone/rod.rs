use calcite_data::BlockState;

use super::super::Level;
use super::super::blocks::Pos;
use super::super::interaction::{facing, is_true, with_bool};

const POWERED: &str = "powered";
const ACTIVATION_TICKS: i32 = 8;
const STRIKE_EVENT: i32 = 3002;

impl Level {
    pub fn strike_lightning_rod(&mut self, state: BlockState, pos: Pos) {
        self.set_block_and_update(pos, with_bool(state, POWERED, true));
        self.update_rod_neighbors(state, pos);
        self.schedule_tick(pos, state.block(), ACTIVATION_TICKS);
        let axis = facing(state).map_or(0, |direction| direction.axis() as i32);
        self.level_event(STRIKE_EVENT, pos, axis);
    }

    pub(super) fn rod_tick(&mut self, state: BlockState, pos: Pos) {
        self.set_block_and_update(pos, with_bool(state, POWERED, false));
        self.update_rod_neighbors(state, pos);
    }

    pub(super) fn rod_placed(&mut self, state: BlockState, pos: Pos, old: BlockState) {
        if state.block() != old.block()
            && is_true(state, POWERED)
            && !self.has_scheduled_tick(pos, state.block())
        {
            self.schedule_tick(pos, state.block(), ACTIVATION_TICKS);
        }
    }

    pub(super) fn rod_removed(&mut self, state: BlockState, pos: Pos) {
        if is_true(state, POWERED) {
            self.update_rod_neighbors(state, pos);
        }
    }

    fn update_rod_neighbors(&mut self, state: BlockState, pos: Pos) {
        if let Some(direction) = facing(state) {
            let front = direction.opposite();
            let orientation = self.initial_orientation(Some(front), None);
            self.update_neighbors_oriented(front.relative(pos), state.block(), orientation);
        }
    }
}
