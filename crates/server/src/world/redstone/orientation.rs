use calcite_data::Direction;
use calcite_random::RandomSource;

use super::super::Level;

const COUNT: i32 = 48;
const Y_AXIS: usize = 1;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SideBias {
    Left,
    Right,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Orientation {
    up: Direction,
    front: Direction,
    bias: SideBias,
}

fn is_negative(direction: Direction) -> bool {
    matches!(
        direction,
        Direction::Down | Direction::North | Direction::West
    )
}

fn toward(axis: usize, negative: bool) -> Direction {
    Direction::ALL
        .into_iter()
        .find(|direction| direction.axis() == axis && is_negative(*direction) == negative)
        .expect("every axis has both directions")
}

fn front_axis(up: Direction, keyed: bool) -> usize {
    if up.axis() == Y_AXIS {
        if keyed { 0 } else { 2 }
    } else if keyed {
        Y_AXIS
    } else {
        2 - up.axis()
    }
}

impl Orientation {
    pub fn index(self) -> i32 {
        let keyed = self.front.axis() == front_axis(self.up, true);
        let front_key = i32::from(keyed) << 1 | i32::from(is_negative(self.front));
        ((((self.up as i32) << 2) + front_key) << 1) + self.bias as i32
    }

    pub fn from_index(index: i32) -> Orientation {
        let up = Direction::ALL[(index >> 3) as usize];
        let front_key = index >> 1 & 3;
        let front = toward(front_axis(up, front_key >> 1 == 1), front_key & 1 == 1);
        let bias = if index & 1 == 0 {
            SideBias::Left
        } else {
            SideBias::Right
        };
        Orientation { up, front, bias }
    }

    pub fn with_up(self, up: Direction) -> Orientation {
        let front = if up == self.front {
            self.up.opposite()
        } else if up == self.front.opposite() {
            self.up
        } else {
            self.front
        };
        Orientation {
            up,
            front,
            bias: self.bias,
        }
    }

    pub fn with_front(self, front: Direction) -> Orientation {
        let up = if front == self.up {
            self.front.opposite()
        } else if front == self.up.opposite() {
            self.front
        } else {
            self.up
        };
        Orientation {
            up,
            front,
            bias: self.bias,
        }
    }

    pub fn with_front_preserve_up(self, front: Direction) -> Orientation {
        if front.axis() == self.up.axis() {
            self
        } else {
            self.with_front(front)
        }
    }

    pub fn with_side_bias(self, bias: SideBias) -> Orientation {
        Orientation { bias, ..self }
    }

    fn side(self) -> Direction {
        let [fx, fy, fz] = self.front.offset();
        let [ux, uy, uz] = self.up.offset();
        let right = [fy * uz - fz * uy, fz * ux - fx * uz, fx * uy - fy * ux];
        let side = Direction::ALL
            .into_iter()
            .find(|direction| direction.offset() == right)
            .expect("front and up are on different axes");
        match self.bias {
            SideBias::Right => side,
            SideBias::Left => side.opposite(),
        }
    }

    pub fn horizontal_directions(self) -> [Direction; 4] {
        let side = self.side();
        [self.front.opposite(), self.front, side, side.opposite()]
    }

    pub fn vertical_directions(self) -> [Direction; 2] {
        [self.up.opposite(), self.up]
    }

    pub fn directions(self) -> [Direction; 6] {
        let [back, front, side, other_side] = self.horizontal_directions();
        let [down, up] = self.vertical_directions();
        [back, front, side, other_side, down, up]
    }
}

pub fn with_front(orientation: Option<Orientation>, front: Direction) -> Option<Orientation> {
    orientation.map(|orientation| orientation.with_front(front))
}

impl Level {
    pub(in crate::world) fn initial_orientation(
        &mut self,
        front: Option<Direction>,
        up: Option<Direction>,
    ) -> Option<Orientation> {
        if !self.redstone.experimental {
            return None;
        }
        let mut orientation = self.random_orientation().with_side_bias(SideBias::Left);
        if let Some(up) = up {
            orientation = orientation.with_up(up);
        }
        if let Some(front) = front {
            orientation = orientation.with_front(front);
        }
        Some(orientation)
    }

    pub(super) fn random_orientation(&mut self) -> Orientation {
        Orientation::from_index(self.random.next_int_bounded(COUNT))
    }
}
