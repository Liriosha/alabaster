use std::collections::{HashMap, VecDeque};

use calcite_data::{Block, BlockState, Direction};
use calcite_worldgen::feature::LevelReader;
use calcite_worldgen::feature::shape::wire::connected;

use super::super::Level;
use super::super::blocks::{Pos, UPDATE_CLIENTS, UPDATE_SKIP_SHAPE_UPDATE_ON_WIRE};
use super::orientation::{Orientation, SideBias};
use super::wire::{is_wire, power};
use super::{POWER, with_number};

const TURNED_OFF_WHILE_TURNING_ON: &str =
    "Turning off wire while trying to turn it on. Should not happen.";

#[derive(Default)]
struct Evaluation {
    turn_off: VecDeque<Pos>,
    turn_on: VecDeque<Pos>,
    updated: Vec<(Pos, Orientation, i32)>,
    slots: HashMap<Pos, usize>,
}

impl Evaluation {
    fn entry(&self, pos: Pos) -> (Orientation, i32) {
        match self.slots.get(&pos) {
            Some(&slot) => (self.updated[slot].1, self.updated[slot].2),
            None => (Orientation::from_index(0), 0),
        }
    }

    fn set_power(&mut self, pos: Pos, power: i32, orientation: Orientation) {
        match self.slots.get(&pos) {
            Some(&slot) => self.updated[slot].2 = power,
            None => {
                self.slots.insert(pos, self.updated.len());
                self.updated.push((pos, orientation, power));
            }
        }
    }

    fn wire_power(&self, pos: Pos, state: BlockState) -> i32 {
        match self.slots.get(&pos) {
            Some(&slot) => self.updated[slot].2,
            None => power(state),
        }
    }
}

fn wire_reaches(state: BlockState, direction: Direction) -> bool {
    match direction {
        Direction::Down => true,
        Direction::Up => false,
        _ => connected(state, direction),
    }
}

impl Level {
    pub(super) fn experimental_power_strength(
        &mut self,
        wire: Block,
        initial: Pos,
        orientation: Option<Orientation>,
        shape_update_initial: bool,
    ) {
        let orientation = match orientation {
            Some(orientation) => orientation,
            None => self.random_orientation(),
        };
        let orientation = orientation
            .with_up(Direction::Up)
            .with_side_bias(SideBias::Left);
        let mut evaluation = Evaluation::default();
        self.calculate_wire_changes(&mut evaluation, initial, orientation);
        let mut changed = Vec::with_capacity(evaluation.updated.len());
        for (index, &(pos, orientation, new_power)) in evaluation.updated.iter().enumerate() {
            let state = self.block(pos);
            if !is_wire(state) || power(state) == new_power {
                continue;
            }
            let mut flags = UPDATE_CLIENTS;
            if !shape_update_initial || index != 0 {
                flags |= UPDATE_SKIP_SHAPE_UPDATE_ON_WIRE;
            }
            self.set_block(pos, with_number(state, POWER, new_power), flags);
            changed.push((pos, orientation));
        }
        self.cause_wire_neighbor_updates(wire, &changed);
    }

    fn cause_wire_neighbor_updates(&mut self, wire: Block, changed: &[(Pos, Orientation)]) {
        for &(pos, orientation) in changed {
            let state = self.block(pos);
            for direction in orientation.directions() {
                if !wire_reaches(state, direction) {
                    continue;
                }
                let neighbor = direction.relative(pos);
                let neighbor_state = self.block(neighbor);
                let neighbor_orientation = orientation.with_front_preserve_up(direction);
                self.neighbor_changed_moved(
                    neighbor_state,
                    neighbor,
                    wire,
                    Some(neighbor_orientation),
                    false,
                );
                if !self.redstone_conductor(neighbor_state, neighbor) {
                    continue;
                }
                for onward in neighbor_orientation.directions() {
                    if onward != direction.opposite() {
                        let onward_orientation =
                            neighbor_orientation.with_front_preserve_up(onward);
                        self.neighbor_changed_at(
                            onward.relative(neighbor),
                            wire,
                            Some(onward_orientation),
                        );
                    }
                }
            }
        }
        if let Some(watched) = &mut self.redstone.wire_orientations {
            watched.extend(
                changed
                    .iter()
                    .map(|&(pos, orientation)| (pos, orientation.index())),
            );
        }
    }

    fn calculate_wire_changes(
        &mut self,
        evaluation: &mut Evaluation,
        initial: Pos,
        orientation: Orientation,
    ) {
        let initial_state = self.block(initial);
        if is_wire(initial_state) {
            evaluation.set_power(initial, power(initial_state), orientation);
            evaluation.turn_off.push_back(initial);
        } else {
            self.propagate_wire_change(evaluation, initial, 0, orientation, true);
        }
        while let Some(pos) = evaluation.turn_off.pop_front() {
            let (orientation, old_power) = evaluation.entry(pos);
            let blocks = |pos: Pos| self.block(pos);
            let block_power = self.wire_block_signal(&blocks, pos);
            let new_power =
                block_power.max(self.incoming_wire_signal(&blocks, pos, |wire, state| {
                    evaluation.wire_power(wire, state)
                }));
            let power_to_set = if new_power < old_power {
                if block_power > 0 && !evaluation.turn_on.contains(&pos) {
                    evaluation.turn_on.push_back(pos);
                }
                0
            } else {
                new_power
            };
            if power_to_set != old_power {
                evaluation.set_power(pos, power_to_set, orientation);
            }
            self.propagate_wire_change(
                evaluation,
                pos,
                power_to_set,
                orientation,
                old_power > new_power,
            );
        }
        while let Some(pos) = evaluation.turn_on.pop_front() {
            let (orientation, old_power) = evaluation.entry(pos);
            let blocks = |pos: Pos| self.block(pos);
            let block_power = self.wire_block_signal(&blocks, pos);
            let new_power =
                block_power.max(self.incoming_wire_signal(&blocks, pos, |wire, state| {
                    evaluation.wire_power(wire, state)
                }));
            if new_power > old_power {
                evaluation.set_power(pos, new_power, orientation);
            } else if new_power < old_power {
                panic!("{TURNED_OFF_WHILE_TURNING_ON}");
            }
            self.propagate_wire_change(evaluation, pos, new_power, orientation, false);
        }
    }

    fn propagate_wire_change(
        &self,
        evaluation: &mut Evaluation,
        pos: Pos,
        new_power: i32,
        orientation: Orientation,
        allow_turning_off: bool,
    ) {
        for horizontal in orientation.horizontal_directions() {
            let wire = horizontal.relative(pos);
            self.enqueue_neighbor_wire(
                evaluation,
                wire,
                new_power,
                orientation.with_front(horizontal),
                allow_turning_off,
            );
        }
        for vertical in orientation.vertical_directions() {
            let offset = vertical.relative(pos);
            let solid = self.redstone_conductor(self.block(offset), offset);
            for horizontal in orientation.horizontal_directions() {
                let reaches = match vertical {
                    Direction::Up => !solid,
                    Direction::Down => {
                        let beside = horizontal.relative(pos);
                        !self.redstone_conductor(self.block(beside), beside)
                    }
                    _ => false,
                };
                if reaches {
                    let wire = horizontal.relative(offset);
                    self.enqueue_neighbor_wire(
                        evaluation,
                        wire,
                        new_power,
                        orientation.with_front(horizontal),
                        allow_turning_off,
                    );
                }
            }
        }
    }

    fn enqueue_neighbor_wire(
        &self,
        evaluation: &mut Evaluation,
        pos: Pos,
        from_power: i32,
        orientation: Orientation,
        allow_turning_off: bool,
    ) {
        let state = self.block(pos);
        if !is_wire(state) {
            return;
        }
        let to_power = evaluation.wire_power(pos, state);
        if to_power < from_power - 1 && !evaluation.turn_on.contains(&pos) {
            evaluation.turn_on.push_back(pos);
            evaluation.set_power(pos, to_power, orientation);
        }
        if allow_turning_off && to_power > from_power && !evaluation.turn_off.contains(&pos) {
            evaluation.turn_off.push_back(pos);
            evaluation.set_power(pos, to_power, orientation);
        }
    }
}
