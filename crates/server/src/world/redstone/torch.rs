use calcite_data::{BlockState, Direction, RedstoneRule};

use super::super::Level;
use super::super::blocks::Pos;
use super::{facing, is_true, with_bool, with_front};

const LIT: &str = "lit";
const TOGGLE_DELAY: i32 = 2;
const RECENT_TOGGLE_TIMER: i64 = 60;
const MAX_RECENT_TOGGLES: usize = 8;
const RESTART_DELAY: i32 = 160;
const BURNOUT_EVENT: i32 = 1502;

fn attached_wall(state: BlockState) -> Option<Direction> {
    if state.block().redstone_rule() == RedstoneRule::WallTorch {
        facing(state).map(Direction::opposite)
    } else {
        None
    }
}

impl Level {
    pub(super) fn torch_neighbor_changed(&mut self, state: BlockState, pos: Pos) {
        if is_true(state, LIT) == self.torch_powered(state, pos)
            && !self.will_tick_this_tick(pos, state.block())
        {
            self.schedule_tick(pos, state.block(), TOGGLE_DELAY);
        }
    }

    pub(super) fn torch_tick(&mut self, state: BlockState, pos: Pos) {
        let powered = self.torch_powered(state, pos);
        let now = self.game_time();
        let toggles = &mut self.redstone.torch_toggles;
        let expired = toggles
            .iter()
            .take_while(|(_, when)| now - when > RECENT_TOGGLE_TIMER)
            .count();
        toggles.drain(..expired);
        if is_true(state, LIT) {
            if powered {
                self.set_block_and_update(pos, with_bool(state, LIT, false));
                if self.toggled_too_often(pos, true) {
                    self.level_event(BURNOUT_EVENT, pos, 0);
                    let block = self.block(pos).block();
                    self.schedule_tick(pos, block, RESTART_DELAY);
                }
            }
        } else if !powered && !self.toggled_too_often(pos, false) {
            self.set_block_and_update(pos, with_bool(state, LIT, true));
        }
    }

    fn torch_powered(&self, state: BlockState, pos: Pos) -> bool {
        let toward = attached_wall(state).unwrap_or(Direction::Down);
        self.has_signal(toward.relative(pos), toward)
    }

    pub(super) fn notify_torch_neighbors(&mut self, state: BlockState, pos: Pos) {
        let orientation = self.initial_orientation(attached_wall(state), Some(Direction::Up));
        for direction in Direction::ALL {
            self.update_neighbors_oriented(
                direction.relative(pos),
                state.block(),
                with_front(orientation, direction),
            );
        }
    }

    fn toggled_too_often(&mut self, pos: Pos, add: bool) -> bool {
        let now = self.game_time();
        let toggles = &mut self.redstone.torch_toggles;
        if add {
            toggles.push((pos, now));
        }
        toggles
            .iter()
            .filter(|(toggled, _)| *toggled == pos)
            .count()
            >= MAX_RECENT_TOGGLES
    }
}
