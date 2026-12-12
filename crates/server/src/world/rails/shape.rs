use calcite_data::{BlockState, Direction, RedstoneRule};

use super::super::Level;
use super::super::blocks::Pos;
use super::super::interaction::{value, with};

const SHAPE: &str = "shape";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shape {
    NorthSouth,
    EastWest,
    AscendingEast,
    AscendingWest,
    AscendingNorth,
    AscendingSouth,
    SouthEast,
    SouthWest,
    NorthWest,
    NorthEast,
}

const NAMES: [(Shape, &str); 10] = [
    (Shape::NorthSouth, "north_south"),
    (Shape::EastWest, "east_west"),
    (Shape::AscendingEast, "ascending_east"),
    (Shape::AscendingWest, "ascending_west"),
    (Shape::AscendingNorth, "ascending_north"),
    (Shape::AscendingSouth, "ascending_south"),
    (Shape::SouthEast, "south_east"),
    (Shape::SouthWest, "south_west"),
    (Shape::NorthWest, "north_west"),
    (Shape::NorthEast, "north_east"),
];

impl Shape {
    pub fn of(state: BlockState) -> Shape {
        let name = value(state, SHAPE).unwrap_or("north_south");
        NAMES
            .iter()
            .find(|(_, known)| *known == name)
            .map_or(Shape::NorthSouth, |(shape, _)| *shape)
    }

    pub fn apply(self, state: BlockState) -> BlockState {
        let name = NAMES
            .iter()
            .find(|(shape, _)| *shape == self)
            .map_or("north_south", |(_, name)| name);
        with(state, SHAPE, name)
    }

    pub fn is_slope(self) -> bool {
        matches!(
            self,
            Shape::AscendingEast
                | Shape::AscendingWest
                | Shape::AscendingNorth
                | Shape::AscendingSouth
        )
    }

    pub fn connections(self, pos: Pos) -> Vec<Pos> {
        let at = |direction: Direction| direction.relative(pos);
        let raised = |direction: Direction| Direction::Up.relative(direction.relative(pos));
        match self {
            Shape::NorthSouth => vec![at(Direction::North), at(Direction::South)],
            Shape::EastWest => vec![at(Direction::West), at(Direction::East)],
            Shape::AscendingEast => vec![at(Direction::West), raised(Direction::East)],
            Shape::AscendingWest => vec![raised(Direction::West), at(Direction::East)],
            Shape::AscendingNorth => vec![raised(Direction::North), at(Direction::South)],
            Shape::AscendingSouth => vec![at(Direction::North), raised(Direction::South)],
            Shape::SouthEast => vec![at(Direction::East), at(Direction::South)],
            Shape::SouthWest => vec![at(Direction::West), at(Direction::South)],
            Shape::NorthWest => vec![at(Direction::West), at(Direction::North)],
            Shape::NorthEast => vec![at(Direction::East), at(Direction::North)],
        }
    }
}

pub fn is_rail_block(state: BlockState) -> bool {
    matches!(
        state.block().redstone_rule(),
        RedstoneRule::Rail | RedstoneRule::PoweredRail | RedstoneRule::DetectorRail
    )
}

pub fn is_rail(state: BlockState) -> bool {
    is_rail_block(state) && in_rails_tag(state)
}

pub fn in_rails_tag(state: BlockState) -> bool {
    state.in_rails()
}

pub fn is_rail_at(level: &Level, pos: Pos) -> bool {
    is_rail(level.block(pos))
}

pub fn is_straight(state: BlockState) -> bool {
    state.block().redstone_rule() != RedstoneRule::Rail
}
