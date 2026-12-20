use calcite_data::{BlockState, Direction};
use calcite_worldgen::feature::survive::{
    is_scaffolding, scaffolding_distance, scaffolding_stability,
};

use super::Level;
use super::blocks::{Pos, UPDATE_ALL, UPDATE_LIMIT};
use super::interaction::{with, with_bool};

const DISTANCE: &str = "distance";
const BOTTOM: &str = "bottom";
const UNSTABLE: i32 = 7;
const TICK_DELAY: i32 = 1;

impl Level {
    pub(in crate::world) fn schedule_scaffolding(&mut self, state: BlockState, pos: Pos) {
        self.schedule_tick(pos, state.block(), TICK_DELAY);
    }

    pub(in crate::world) fn scaffolding_tick(&mut self, state: BlockState, pos: Pos) {
        let distance = scaffolding_distance(self, pos);
        let bottom = distance > 0 && !is_scaffolding(self.block(Direction::Down.relative(pos)));
        let updated = with_bool(with(state, DISTANCE, &distance.to_string()), BOTTOM, bottom);
        if distance == UNSTABLE {
            if scaffolding_stability(state) == UNSTABLE {
                self.fall(updated, pos, None, true);
            } else {
                self.destroy_block(pos, true, UPDATE_LIMIT);
            }
        } else if state != updated {
            self.set_block(pos, updated, UPDATE_ALL);
        }
    }
}
