use super::{NavigationLevel, NavigationMob, PathNavigation};
use crate::blocks::BlockPathTypes;
use crate::pos::{block_of, floor};
use crate::tuning::tuning;

impl PathNavigation {
    pub(super) fn surface_position<L: NavigationLevel>(
        &self,
        level: &L,
        [x, y, z]: [i32; 3],
    ) -> [i32; 3] {
        let blocks = BlockPathTypes::current();
        let state = |y: i32| chunk_state(level, x, y, z);
        let mut y = y;
        if blocks.is_air(state(y)) {
            let mut column = y - 1;
            while column >= level.min_y() && blocks.is_air(state(column)) {
                column -= 1;
            }
            if column >= level.min_y() {
                return [x, column + 1, z];
            }
            column = y + 1;
            while column <= level.max_y() && blocks.is_air(state(column)) {
                column += 1;
            }
            y = column;
        }
        if !blocks.is_solid(state(y)) {
            return [x, y, z];
        }
        let mut column = y + 1;
        while column <= level.max_y() && blocks.is_solid(state(column)) {
            column += 1;
        }
        [x, column, z]
    }

    pub(super) fn surface_y<L: NavigationLevel>(&self, level: &L, mob: &impl NavigationMob) -> i32 {
        let body = mob.path_body();
        let [x, y, z] = body.position;
        if !(body.in_floatable_fluid && self.can_float()) {
            return floor(y + 0.5);
        }
        let blocks = BlockPathTypes::current();
        let block_y = body.block_position()[1];
        let mut surface = block_y;
        let [column_x, _, column_z] = block_of([x, f64::from(surface), z]);
        let mut state = level.block_state(column_x, surface, column_z);
        let mut steps = 0;
        while blocks.has_floatable_fluid(state) {
            surface += 1;
            state = level.block_state(column_x, surface, column_z);
            steps += 1;
            if steps > tuning().navigation.surface_search_steps {
                return block_y;
            }
        }
        surface
    }
}

fn chunk_state<L: NavigationLevel>(level: &L, x: i32, y: i32, z: i32) -> calcite_data::BlockState {
    if y < level.min_y() || y > level.max_y() {
        return calcite_data::BlockState::AIR;
    }
    level.block_state(x, y, z)
}
