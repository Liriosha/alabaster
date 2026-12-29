use std::cell::Cell;

use calcite_data::{Block, BlockState, Direction, RedstoneRule};
use calcite_java::{block_pos_hash, hash_map_order_of};
use calcite_worldgen::feature::LevelReader;
pub use calcite_worldgen::feature::shape::wire::power;
use calcite_worldgen::feature::shape::wire::with_power;
use calcite_worldgen::feature::shape::wire::{can_survive_on, connected, connection_state, side};

use super::super::Level;
use super::super::blocks::{Pos, UPDATE_ALL, UPDATE_CLIENTS};
use super::wire_targets::{ReadChunks, read_bit};
use super::{MAX_SIGNAL, Orientation};

const HORIZONTAL: [Direction; 4] = [
    Direction::North,
    Direction::East,
    Direction::South,
    Direction::West,
];
const VERTICAL: [Direction; 2] = [Direction::Up, Direction::Down];
const NONE: &str = "none";

const UPDATED: usize = 7;
const READ_REACH: i32 = 2;

fn reads_one_chunk([x, _, z]: Pos) -> bool {
    let inside = |coordinate: i32| (READ_REACH..16 - READ_REACH).contains(&(coordinate & 15));
    inside(x) && inside(z)
}

pub(super) fn is_wire(state: BlockState) -> bool {
    state.block().redstone_rule() == RedstoneRule::Wire
}

impl Level {
    pub(super) fn wire_signal(&self, state: BlockState, pos: Pos, direction: Direction) -> i32 {
        if self.redstone.silent_wires.get() || direction == Direction::Down {
            return 0;
        }
        let power = power(state);
        if power == 0 || direction == Direction::Up {
            return power;
        }
        if connected(connection_state(self, state, pos), direction.opposite()) {
            power
        } else {
            0
        }
    }

    pub(super) fn wire_neighbor_changed(
        &mut self,
        state: BlockState,
        pos: Pos,
        source: Block,
        orientation: Option<Orientation>,
    ) {
        if source == state.block() && self.redstone.experimental {
            return;
        }
        if can_survive_on(self, Direction::Down.relative(pos)) {
            self.update_power_strength(state, pos, orientation, false);
        } else {
            self.drop_resources(state, pos);
            self.set_block(pos, state.fluid_block(), UPDATE_ALL);
        }
    }

    pub(super) fn wire_placed(&mut self, state: BlockState, pos: Pos) {
        self.update_power_strength(state, pos, None, true);
        for direction in VERTICAL {
            self.update_neighbors_at(direction.relative(pos), state.block());
        }
        self.update_neighbors_of_neighboring_wires(pos, state);
    }

    pub(super) fn wire_removed(&mut self, state: BlockState, pos: Pos) {
        for direction in Direction::ALL {
            self.update_neighbors_at(direction.relative(pos), state.block());
        }
        self.update_power_strength(state, pos, None, false);
        self.update_neighbors_of_neighboring_wires(pos, state);
    }

    pub(in crate::world) fn wire_indirect_shapes(
        &mut self,
        state: BlockState,
        pos: Pos,
        flags: u32,
        limit: i32,
    ) {
        for direction in HORIZONTAL {
            let beside = direction.relative(pos);
            if side(state, direction) == NONE || is_wire(self.block(beside)) {
                continue;
            }
            for vertical in [Direction::Down, Direction::Up] {
                let wire = vertical.relative(beside);
                if is_wire(self.block(wire)) {
                    let neighbor = direction.opposite().relative(wire);
                    let neighbor_state = self.block(neighbor);
                    self.neighbor_shape_changed(
                        direction.opposite(),
                        wire,
                        neighbor_state,
                        flags,
                        limit,
                    );
                }
            }
        }
    }

    fn update_power_strength(
        &mut self,
        state: BlockState,
        pos: Pos,
        orientation: Option<Orientation>,
        shape_update_initial: bool,
    ) {
        if self.redstone.experimental {
            self.experimental_power_strength(state.block(), pos, orientation, shape_update_initial);
        } else {
            self.default_power_strength(state, pos);
        }
    }

    fn default_power_strength(&mut self, state: BlockState, pos: Pos) {
        let target = self.target_strength(pos);
        if power(state) == target {
            return;
        }
        if self.block(pos) == state {
            let (writes, rewrites) = (self.chunks.writes(), self.chunks.rewrites());
            let own = self.redstone.targets.known(pos, rewrites);
            self.set_block(pos, with_power(state, target), UPDATE_CLIENTS);
            if let Some(own) = own
                && self.chunks.writes() == writes + 1
                && self.chunks.rewrites() == rewrites
            {
                self.redstone.targets.restore(own);
            }
        }
        let mut positions = [pos; UPDATED];
        for (updated, direction) in positions[1..].iter_mut().zip(Direction::ALL) {
            *updated = direction.relative(pos);
        }
        for index in hash_map_order_of(positions.map(block_pos_hash)) {
            self.update_neighbors_at(positions[index], state.block());
        }
    }

    pub(super) fn wire_block_signal(&self, blocks: &impl Fn(Pos) -> BlockState, pos: Pos) -> i32 {
        self.redstone.silent_wires.set(true);
        let block_signal = self.best_neighbor_signal_in(blocks, pos);
        self.redstone.silent_wires.set(false);
        block_signal
    }

    fn target_strength(&mut self, pos: Pos) -> i32 {
        let rewrites = self.chunks.rewrites();
        if let Some(known) = self.redstone.targets.known(pos, rewrites) {
            for chunk in known.chunks() {
                self.touch_chunk(chunk);
            }
            return known.strength();
        }
        self.redstone.varying.set(false);
        let (target, read, chunks) = self.read_target_strength(pos);
        if !self.redstone.varying.get() {
            self.redstone
                .targets
                .remember(pos, rewrites, target, read, chunks);
        }
        target
    }

    fn read_target_strength(&self, pos: Pos) -> (i32, u128, ReadChunks) {
        let chunk = (pos[0] >> 4, pos[2] >> 4);
        let read = Cell::new(0);
        let see = |block: Pos| match read_bit(pos, block) {
            Some(bit) => read.set(read.get() | bit),
            None => self.redstone.varying.set(true),
        };
        let mut chunks = ReadChunks::around(pos);
        if reads_one_chunk(pos)
            && self.is_inside_build_height(pos[1])
            && let Some(blocks) = self.chunk_blocks(chunk)
        {
            self.touch_chunk(chunk);
            chunks.add(chunk);
            let blocks = |block: Pos| {
                see(block);
                blocks(block)
            };
            return (self.target_strength_in(&blocks, pos), read.get(), chunks);
        }
        let walked = Cell::new(chunks);
        let blocks = |block: Pos| {
            see(block);
            let chunk = (block[0] >> 4, block[2] >> 4);
            let mut chunks = walked.get();
            if self.is_in_valid_bounds(block) && !chunks.ends_at(chunk) {
                if !chunks.add(chunk) || self.chunks.get(&chunk).is_none() {
                    self.redstone.varying.set(true);
                }
                walked.set(chunks);
            }
            self.block(block)
        };
        (
            self.target_strength_in(&blocks, pos),
            read.get(),
            walked.get(),
        )
    }

    fn target_strength_in(&self, blocks: &impl Fn(Pos) -> BlockState, pos: Pos) -> i32 {
        let block_signal = self.wire_block_signal(blocks, pos);
        if block_signal == MAX_SIGNAL {
            return block_signal;
        }
        block_signal.max(self.incoming_wire_signal(blocks, pos, |_, state| power(state)))
    }

    pub(super) fn incoming_wire_signal(
        &self,
        blocks: &impl Fn(Pos) -> BlockState,
        pos: Pos,
        wire_power: impl Fn(Pos, BlockState) -> i32,
    ) -> i32 {
        let above = Direction::Up.relative(pos);
        let above_conductor = self.conductor(blocks(above), above);
        let mut signal = 0;
        for direction in HORIZONTAL {
            let neighbor = direction.relative(pos);
            let state = blocks(neighbor);
            signal = signal.max(wire_power(neighbor, state));
            let conductor = self.conductor(state, neighbor);
            if conductor && !above_conductor {
                let above = Direction::Up.relative(neighbor);
                signal = signal.max(wire_power(above, blocks(above)));
            } else if !conductor {
                let below = Direction::Down.relative(neighbor);
                signal = signal.max(wire_power(below, blocks(below)));
            }
        }
        (signal - 1).max(0)
    }

    fn update_neighbors_of_neighboring_wires(&mut self, pos: Pos, state: BlockState) {
        for direction in HORIZONTAL {
            self.check_corner_change_at(direction.relative(pos), state);
        }
        for direction in HORIZONTAL {
            let target = direction.relative(pos);
            if self.redstone_conductor(self.block(target), target) {
                self.check_corner_change_at(Direction::Up.relative(target), state);
            } else {
                self.check_corner_change_at(Direction::Down.relative(target), state);
            }
        }
    }

    fn check_corner_change_at(&mut self, pos: Pos, wire: BlockState) {
        if is_wire(self.block(pos)) {
            self.update_neighbors_at(pos, wire.block());
            for direction in Direction::ALL {
                self.update_neighbors_at(direction.relative(pos), wire.block());
            }
        }
    }
}
