use calcite_data::{BlockState, Direction};

use super::super::Level;
use super::super::blocks::{Pos, UPDATE_ALL};
use super::shape::{Shape, is_rail_at, is_straight};

const HORIZONTAL: [Direction; 4] = [
    Direction::North,
    Direction::East,
    Direction::South,
    Direction::West,
];

pub struct RailState {
    pub pos: Pos,
    pub state: BlockState,
    straight: bool,
    pub connections: Vec<Pos>,
}

impl RailState {
    pub fn new(pos: Pos, state: BlockState) -> RailState {
        RailState {
            pos,
            state,
            straight: is_straight(state),
            connections: Shape::of(state).connections(pos),
        }
    }

    fn at(level: &Level, pos: Pos) -> Option<RailState> {
        [
            pos,
            Direction::Up.relative(pos),
            Direction::Down.relative(pos),
        ]
        .into_iter()
        .find(|&candidate| is_rail_at(level, candidate))
        .map(|found| RailState::new(found, level.block(found)))
    }

    fn remove_soft_connections(&mut self, level: &Level) {
        let mut index = 0;
        while index < self.connections.len() {
            match RailState::at(level, self.connections[index])
                .filter(|rail| rail.has_connection(self.pos))
            {
                Some(rail) => {
                    self.connections[index] = rail.pos;
                    index += 1;
                }
                None => {
                    self.connections.remove(index);
                }
            }
        }
    }

    fn has_rail(level: &Level, pos: Pos) -> bool {
        [
            pos,
            Direction::Up.relative(pos),
            Direction::Down.relative(pos),
        ]
        .into_iter()
        .any(|candidate| is_rail_at(level, candidate))
    }

    fn has_connection(&self, [x, _, z]: Pos) -> bool {
        self.connections
            .iter()
            .any(|&[cx, _, cz]| cx == x && cz == z)
    }

    pub fn count_potential_connections(&self, level: &Level) -> usize {
        HORIZONTAL
            .iter()
            .filter(|direction| RailState::has_rail(level, direction.relative(self.pos)))
            .count()
    }

    fn can_connect_to(&self, rail: &RailState) -> bool {
        self.has_connection(rail.pos) || self.connections.len() != 2
    }

    fn connect_to(&mut self, level: &mut Level, rail: &RailState) {
        self.connections.push(rail.pos);
        let [n, s, w, e] = [
            Direction::North,
            Direction::South,
            Direction::West,
            Direction::East,
        ]
        .map(|direction| self.has_connection(direction.relative(self.pos)));
        let mut shape = None;
        if n || s {
            shape = Some(Shape::NorthSouth);
        }
        if w || e {
            shape = Some(Shape::EastWest);
        }
        if !self.straight {
            shape = curve(shape, [n, s, w, e]);
        }
        let shape = self.ascend(level, shape).unwrap_or(Shape::NorthSouth);
        self.state = shape.apply(self.state);
        level.set_block(self.pos, self.state, UPDATE_ALL);
    }

    fn ascend(&self, level: &Level, shape: Option<Shape>) -> Option<Shape> {
        let raised = |direction: Direction| {
            is_rail_at(level, Direction::Up.relative(direction.relative(self.pos)))
        };
        let mut shape = shape;
        if shape == Some(Shape::NorthSouth) {
            if raised(Direction::North) {
                shape = Some(Shape::AscendingNorth);
            }
            if raised(Direction::South) {
                shape = Some(Shape::AscendingSouth);
            }
        }
        if shape == Some(Shape::EastWest) {
            if raised(Direction::East) {
                shape = Some(Shape::AscendingEast);
            }
            if raised(Direction::West) {
                shape = Some(Shape::AscendingWest);
            }
        }
        shape
    }

    fn has_neighbor_rail(&self, level: &Level, pos: Pos) -> bool {
        let Some(mut neighbor) = RailState::at(level, pos) else {
            return false;
        };
        neighbor.remove_soft_connections(level);
        neighbor.can_connect_to(self)
    }

    pub fn place(
        mut self,
        level: &mut Level,
        has_signal: bool,
        first: bool,
        default: Shape,
    ) -> RailState {
        let [n, s, w, e] = [
            Direction::North,
            Direction::South,
            Direction::West,
            Direction::East,
        ]
        .map(|direction| self.has_neighbor_rail(level, direction.relative(self.pos)));
        let (north_or_south, west_or_east) = (n || s, w || e);
        let mut shape = None;
        if north_or_south && !west_or_east {
            shape = Some(Shape::NorthSouth);
        }
        if west_or_east && !north_or_south {
            shape = Some(Shape::EastWest);
        }
        if !self.straight {
            shape = curve(shape, [n, s, w, e]);
        }
        if shape.is_none() {
            shape = match (north_or_south, west_or_east) {
                (true, true) => Some(default),
                (true, false) => Some(Shape::NorthSouth),
                (false, true) => Some(Shape::EastWest),
                (false, false) => None,
            };
            if !self.straight {
                shape = powered_curve(shape, has_signal, [n, s, w, e]);
            }
        }
        let shape = self.ascend(level, shape).unwrap_or(default);
        self.connections = shape.connections(self.pos);
        self.state = shape.apply(self.state);
        if first || level.block(self.pos) != self.state {
            level.set_block(self.pos, self.state, UPDATE_ALL);
            for index in 0..self.connections.len() {
                let Some(mut neighbor) = RailState::at(level, self.connections[index]) else {
                    continue;
                };
                neighbor.remove_soft_connections(level);
                if neighbor.can_connect_to(&self) {
                    neighbor.connect_to(level, &self);
                }
            }
        }
        self
    }
}

fn curve(shape: Option<Shape>, [n, s, w, e]: [bool; 4]) -> Option<Shape> {
    let mut shape = shape;
    if s && e && !n && !w {
        shape = Some(Shape::SouthEast);
    }
    if s && w && !n && !e {
        shape = Some(Shape::SouthWest);
    }
    if n && w && !s && !e {
        shape = Some(Shape::NorthWest);
    }
    if n && e && !s && !w {
        shape = Some(Shape::NorthEast);
    }
    shape
}

fn powered_curve(shape: Option<Shape>, has_signal: bool, [n, s, w, e]: [bool; 4]) -> Option<Shape> {
    let corners = [
        (s && e, Shape::SouthEast),
        (s && w, Shape::SouthWest),
        (n && e, Shape::NorthEast),
        (n && w, Shape::NorthWest),
    ];
    let order: [usize; 4] = if has_signal {
        [0, 1, 2, 3]
    } else {
        [3, 2, 1, 0]
    };
    order.iter().map(|&index| corners[index]).fold(
        shape,
        |shape, (joined, corner)| if joined { Some(corner) } else { shape },
    )
}
