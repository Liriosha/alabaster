use calcite_data::{BlockState, Direction, RedstoneRule};
use calcite_physics::SupportType;
use calcite_worldgen::feature::LevelReader;
use calcite_worldgen::feature::shape::alternate_signal;

use super::super::Level;
use super::super::block_entities::Data;
use super::super::blocks::{Pos, UPDATE_ALL, UPDATE_CLIENTS};
use super::super::scheduled::{EXTREMELY_HIGH, HIGH, NORMAL, VERY_HIGH};
use super::{MAX_SIGNAL, POWERED, facing, is_diode, is_true, number, value, wire, with_powered};

const DELAY: &str = "delay";
const MODE: &str = "mode";
const SUBTRACT: &str = "subtract";
const COMPARATOR_DELAY: i32 = 2;

fn is_comparator(state: BlockState) -> bool {
    state.block().redstone_rule() == RedstoneRule::Comparator
}

fn subtracts(state: BlockState) -> bool {
    value(state, MODE) == Some(SUBTRACT)
}

fn delay(state: BlockState) -> i32 {
    if is_comparator(state) {
        COMPARATOR_DELAY
    } else {
        number(state, DELAY) * 2
    }
}

impl Level {
    pub(super) fn comparator_signal(
        &self,
        state: BlockState,
        pos: Pos,
        direction: Direction,
    ) -> i32 {
        if !is_true(state, POWERED) || facing(state) != Some(direction) {
            return 0;
        }
        self.comparator_output(pos)
    }

    pub(super) fn diode_neighbor_changed(&mut self, state: BlockState, pos: Pos) {
        if self.block(pos).block() != state.block() {
            return;
        }
        let below = Direction::Down.relative(pos);
        if self.face_sturdy(self.block(below), below, Direction::Up, SupportType::Rigid) {
            if is_comparator(state) {
                self.comparator_check_tick(state, pos);
            } else {
                self.repeater_check_tick(state, pos);
            }
            return;
        }
        self.drop_resources(state, pos);
        self.set_block(pos, state.fluid_block(), UPDATE_ALL);
        self.update_all_neighbors(pos, state.block());
    }

    pub(super) fn repeater_tick(&mut self, state: BlockState, pos: Pos) {
        if self.is_locked(state, pos) {
            return;
        }
        let on = is_true(state, POWERED);
        let should_turn_on = self.diode_input(state, pos) > 0;
        if on && !should_turn_on {
            self.set_block(pos, with_powered(state, false), UPDATE_CLIENTS);
        } else if !on {
            self.set_block(pos, with_powered(state, true), UPDATE_CLIENTS);
            if !should_turn_on {
                self.schedule_tick_with(pos, state.block(), delay(state), VERY_HIGH);
            }
        }
    }

    pub(in crate::world) fn refresh_comparator(&mut self, state: BlockState, pos: Pos) {
        self.unpack_comparator_source(state, pos);
        let output = self.comparator_output_target(state, pos);
        let old = self.comparator_output(pos);
        if let Some(entity) = self.block_entity_mut(pos)
            && let Data::Comparator(signal) = &mut entity.data
        {
            *signal = output;
        }
        if old == output && subtracts(state) {
            return;
        }
        let source_on = self.comparator_should_turn_on(state, pos);
        let on = is_true(state, POWERED);
        if on && !source_on {
            self.set_block(pos, with_powered(state, false), UPDATE_CLIENTS);
        } else if !on && source_on {
            self.set_block(pos, with_powered(state, true), UPDATE_CLIENTS);
        }
        self.update_neighbors_in_front(pos, state, Some(Direction::Up));
    }

    fn repeater_check_tick(&mut self, state: BlockState, pos: Pos) {
        if self.is_locked(state, pos) {
            return;
        }
        let on = is_true(state, POWERED);
        let should_turn_on = self.diode_input(state, pos) > 0;
        if on == should_turn_on || self.will_tick_this_tick(pos, state.block()) {
            return;
        }
        let priority = if self.should_prioritize(state, pos) {
            EXTREMELY_HIGH
        } else if on {
            VERY_HIGH
        } else {
            HIGH
        };
        self.schedule_tick_with(pos, state.block(), delay(state), priority);
    }

    fn comparator_check_tick(&mut self, state: BlockState, pos: Pos) {
        if self.will_tick_this_tick(pos, state.block()) {
            return;
        }
        self.unpack_comparator_source(state, pos);
        let output = self.comparator_output_target(state, pos);
        let old = self.comparator_output(pos);
        if output != old || is_true(state, POWERED) != self.comparator_should_turn_on(state, pos) {
            let priority = if self.should_prioritize(state, pos) {
                HIGH
            } else {
                NORMAL
            };
            self.schedule_tick_with(pos, state.block(), COMPARATOR_DELAY, priority);
        }
    }

    fn comparator_output(&self, pos: Pos) -> i32 {
        match self.block_entity(pos).map(|entity| &entity.data) {
            Some(Data::Comparator(signal)) => *signal,
            _ => 0,
        }
    }

    fn comparator_output_target(&self, state: BlockState, pos: Pos) -> i32 {
        let input = self.comparator_input(state, pos);
        if input == 0 {
            return 0;
        }
        let alternate = self.alternate_signal(state, pos, false);
        if alternate > input {
            0
        } else if subtracts(state) {
            input - alternate
        } else {
            input
        }
    }

    pub(in crate::world) fn diode_should_turn_on(&self, state: BlockState, pos: Pos) -> bool {
        if is_comparator(state) {
            self.comparator_should_turn_on(state, pos)
        } else {
            self.diode_input(state, pos) > 0
        }
    }

    fn comparator_should_turn_on(&self, state: BlockState, pos: Pos) -> bool {
        let input = self.comparator_input(state, pos);
        if input == 0 {
            return false;
        }
        let side = self.alternate_signal(state, pos, false);
        input > side || input == side && !subtracts(state)
    }

    fn unpack_comparator_source(&mut self, state: BlockState, pos: Pos) {
        let Some(direction) = facing(state) else {
            return;
        };
        let target = direction.relative(pos);
        let target_state = self.block(target);
        if target_state.has_analog_output_signal() {
            self.unpack_analog_containers(target_state, target);
        } else if self.diode_input(state, pos) < MAX_SIGNAL
            && self.redstone_conductor(target_state, target)
        {
            let behind = direction.relative(target);
            let behind_state = self.block(behind);
            if behind_state.has_analog_output_signal() {
                self.unpack_analog_containers(behind_state, behind);
            }
        }
    }

    fn comparator_input(&self, state: BlockState, pos: Pos) -> i32 {
        let mut result = self.diode_input(state, pos);
        let Some(direction) = facing(state) else {
            return result;
        };
        let target = direction.relative(pos);
        let target_state = self.block(target);
        if target_state.has_analog_output_signal() {
            result = self.analog_output_signal(target_state, target, direction.opposite());
        } else if result < MAX_SIGNAL && self.redstone_conductor(target_state, target) {
            let behind = direction.relative(target);
            let behind_state = self.block(behind);
            let frame = self.frames.output_at(behind, direction);
            let block = behind_state
                .has_analog_output_signal()
                .then(|| self.analog_output_signal(behind_state, behind, direction.opposite()));
            if let Some(signal) = frame.max(block) {
                result = signal;
            }
        }
        result
    }

    fn diode_input(&self, state: BlockState, pos: Pos) -> i32 {
        let Some(direction) = facing(state) else {
            return 0;
        };
        let target = direction.relative(pos);
        let input = self.signal(target, direction);
        if input >= MAX_SIGNAL {
            return input;
        }
        input.max(wire::power(self.block(target)))
    }

    fn is_locked(&self, state: BlockState, pos: Pos) -> bool {
        !is_comparator(state) && self.alternate_signal(state, pos, true) > 0
    }

    fn alternate_signal(&self, state: BlockState, pos: Pos, only_diodes: bool) -> i32 {
        alternate_signal(self, state, pos, only_diodes)
    }

    fn should_prioritize(&self, state: BlockState, pos: Pos) -> bool {
        let Some(direction) = facing(state).map(Direction::opposite) else {
            return false;
        };
        let opposite = self.block(direction.relative(pos));
        is_diode(opposite.block().redstone_rule()) && facing(opposite) != Some(direction)
    }
}
