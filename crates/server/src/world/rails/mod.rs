mod shape;
mod state;

use calcite_data::{Block, BlockState, Direction, RedstoneRule};
use calcite_physics::SupportType;
use calcite_worldgen::feature::LevelReader;

use super::Level;
use super::blocks::{Pos, UPDATE_ALL, UPDATE_MOVE_BY_PISTON};
use super::interaction::{can_survive, is_true, with_bool};
use super::plates::CartCargo;
use super::redstone::container_signal;
use crate::physics::Aabb;
use shape::{Shape, is_straight};
use state::RailState;

pub use shape::{Shape as RailShape, in_rails_tag, is_rail, is_rail_block};

const POWERED: &str = "powered";
const MAX_POWER_SEARCH: i32 = 8;
const PRESSED_CHECK_PERIOD: i32 = 20;
const DETECTOR_INSET: f64 = 0.2;

fn detector_area([x, y, z]: Pos) -> Aabb {
    let [x, y, z] = [f64::from(x), f64::from(y), f64::from(z)];
    Aabb::new(
        [x + DETECTOR_INSET, y, z + DETECTOR_INSET],
        [
            x + 1.0 - DETECTOR_INSET,
            y + 1.0 - DETECTOR_INSET,
            z + 1.0 - DETECTOR_INSET,
        ],
    )
}

impl Level {
    pub(in crate::world) fn rail_placed(
        &mut self,
        state: BlockState,
        pos: Pos,
        old: BlockState,
        moved: bool,
    ) {
        if old.block() == state.block() {
            return;
        }
        let updated = self.update_rail(state, pos, moved);
        if state.block().redstone_rule() == RedstoneRule::DetectorRail {
            self.check_pressed(updated, pos);
        }
    }

    fn update_rail(&mut self, state: BlockState, pos: Pos, moved: bool) -> BlockState {
        let updated = self.update_rail_direction(state, pos, true);
        if is_straight(state) {
            self.neighbor_changed_moved(updated, pos, state.block(), None, moved);
        }
        updated
    }

    fn update_rail_direction(&mut self, state: BlockState, pos: Pos, first: bool) -> BlockState {
        let signal = self.has_neighbor_signal(pos);
        RailState::new(pos, state)
            .place(self, signal, first, Shape::of(state))
            .state
    }

    pub(in crate::world) fn rail_neighbor_changed(
        &mut self,
        state: BlockState,
        pos: Pos,
        source: Block,
        moved: bool,
    ) {
        if self.block(pos).block() != state.block() {
            return;
        }
        if self.rail_should_be_removed(pos, Shape::of(state)) {
            self.drop_resources(state, pos);
            let flags = UPDATE_ALL | if moved { UPDATE_MOVE_BY_PISTON } else { 0 };
            self.set_block(pos, self.block(pos).fluid_block(), flags);
            return;
        }
        match state.block().redstone_rule() {
            RedstoneRule::Rail => self.rail_signal_changed(state, pos, source),
            RedstoneRule::PoweredRail => self.powered_rail_changed(state, pos),
            _ => {}
        }
    }

    fn rail_should_be_removed(&self, pos: Pos, shape: Shape) -> bool {
        let rigid = |pos: Pos, face: Direction| {
            self.face_sturdy(self.block(pos), pos, face, SupportType::Rigid)
        };
        if !rigid(Direction::Down.relative(pos), Direction::Up) {
            return true;
        }
        let toward = match shape {
            Shape::AscendingEast => Direction::East,
            Shape::AscendingWest => Direction::West,
            Shape::AscendingNorth => Direction::North,
            Shape::AscendingSouth => Direction::South,
            _ => return false,
        };
        !rigid(toward.relative(pos), Direction::Up)
    }

    fn rail_signal_changed(&mut self, state: BlockState, pos: Pos, source: Block) {
        let three_ways = RailState::new(pos, state).count_potential_connections(self) == 3;
        if source.default_state().is_signal_source() && three_ways {
            self.update_rail_direction(state, pos, false);
        }
    }

    fn powered_rail_changed(&mut self, state: BlockState, pos: Pos) {
        let powered = is_true(state, POWERED);
        let should_power = self.has_neighbor_signal(pos)
            || self.find_powered_rail_signal(pos, state, true, 0)
            || self.find_powered_rail_signal(pos, state, false, 0);
        if should_power == powered {
            return;
        }
        self.set_block(pos, with_bool(state, POWERED, should_power), UPDATE_ALL);
        self.update_neighbors_at(Direction::Down.relative(pos), state.block());
        if Shape::of(state).is_slope() {
            self.update_neighbors_at(Direction::Up.relative(pos), state.block());
        }
    }

    fn find_powered_rail_signal(
        &self,
        [x, y, z]: Pos,
        state: BlockState,
        forward: bool,
        depth: i32,
    ) -> bool {
        if depth >= MAX_POWER_SEARCH {
            return false;
        }
        let step = |ahead: i32, behind: i32| if forward { ahead } else { behind };
        let (offset, below, along) = match Shape::of(state) {
            Shape::NorthSouth => ([0, 0, step(1, -1)], true, Shape::NorthSouth),
            Shape::EastWest => ([step(-1, 1), 0, 0], true, Shape::EastWest),
            Shape::AscendingEast => ([step(-1, 1), step(0, 1), 0], forward, Shape::EastWest),
            Shape::AscendingWest => ([step(-1, 1), step(1, 0), 0], !forward, Shape::EastWest),
            Shape::AscendingNorth => ([0, step(0, 1), step(1, -1)], forward, Shape::NorthSouth),
            Shape::AscendingSouth => ([0, step(1, 0), step(1, -1)], !forward, Shape::NorthSouth),
            other => ([0, 0, 0], true, other),
        };
        let next = [x + offset[0], y + offset[1], z + offset[2]];
        self.same_rail_with_power(state.block(), next, forward, depth, along)
            || below
                && self.same_rail_with_power(
                    state.block(),
                    Direction::Down.relative(next),
                    forward,
                    depth,
                    along,
                )
    }

    fn same_rail_with_power(
        &self,
        block: Block,
        pos: Pos,
        forward: bool,
        depth: i32,
        along: Shape,
    ) -> bool {
        let state = self.block(pos);
        if state.block() != block {
            return false;
        }
        let shape = Shape::of(state);
        let crosses_north_south = matches!(
            shape,
            Shape::NorthSouth | Shape::AscendingNorth | Shape::AscendingSouth
        );
        let crosses_east_west = matches!(
            shape,
            Shape::EastWest | Shape::AscendingEast | Shape::AscendingWest
        );
        if along == Shape::EastWest && crosses_north_south
            || along == Shape::NorthSouth && crosses_east_west
        {
            return false;
        }
        if !is_true(state, POWERED) {
            return false;
        }
        self.has_neighbor_signal(pos)
            || self.find_powered_rail_signal(pos, state, forward, depth + 1)
    }

    pub(in crate::world) fn rail_removed(&mut self, state: BlockState, pos: Pos, moved: bool) {
        if moved {
            return;
        }
        let block = state.block();
        if Shape::of(state).is_slope() {
            self.update_neighbors_at(Direction::Up.relative(pos), block);
        }
        if is_straight(state) {
            self.update_neighbors_at(pos, block);
            self.update_neighbors_at(Direction::Down.relative(pos), block);
        }
    }

    pub(in crate::world) fn detector_rail_tick(&mut self, state: BlockState, pos: Pos) {
        if is_true(state, POWERED) {
            self.check_pressed(state, pos);
        }
    }

    pub fn step_on_detector(&mut self, pos: Pos, state: BlockState) {
        if !is_true(state, POWERED) {
            self.check_pressed(state, pos);
        }
    }

    fn check_pressed(&mut self, state: BlockState, pos: Pos) {
        if !can_survive(self, state, pos).unwrap_or(true)
            || self.block(pos).block() != state.block()
        {
            return;
        }
        let was_pressed = is_true(state, POWERED);
        let pressed = self.occupants.carts(detector_area(pos)).next().is_some();
        if pressed != was_pressed {
            let changed = with_bool(state, POWERED, pressed);
            self.set_block(pos, changed, UPDATE_ALL);
            for connection in RailState::new(pos, changed).connections {
                let connected = self.block(connection);
                self.neighbor_changed(connected, connection, connected.block());
            }
            self.update_neighbors_at(pos, state.block());
            self.update_neighbors_at(Direction::Down.relative(pos), state.block());
        }
        if pressed {
            self.schedule_tick(pos, state.block(), PRESSED_CHECK_PERIOD);
        }
        self.update_neighbour_for_output_signal(pos, state.block());
    }

    pub(in crate::world) fn detector_signal(&self, state: BlockState, pos: Pos) -> i32 {
        if !is_true(state, POWERED) {
            return 0;
        }
        if let Some(successes) = self
            .occupants
            .carts(detector_area(pos))
            .find_map(|cart| cart.command_successes)
        {
            return successes;
        }
        match self
            .occupants
            .carts(detector_area(pos))
            .find_map(|cart| cart.cargo.as_ref())
        {
            Some(CartCargo::Signal(signal)) => *signal,
            Some(CartCargo::Packed(slots)) => {
                container_signal(&[&self.unpacked_cargo(slots).container_items()])
            }
            None => 0,
        }
    }
}
