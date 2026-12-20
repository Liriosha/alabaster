use calcite_data::Direction;
use calcite_random::RandomSource;

pub use calcite_worldgen::template::geometry::*;

pub const HORIZONTAL: [Direction; 4] = [
    Direction::North,
    Direction::East,
    Direction::South,
    Direction::West,
];

pub fn random_horizontal(random: &mut impl RandomSource) -> Direction {
    HORIZONTAL[random.next_int_bounded(4) as usize]
}

pub fn data_2d(direction: Direction) -> i32 {
    match direction {
        Direction::South => 0,
        Direction::West => 1,
        Direction::North => 2,
        Direction::East => 3,
        _ => -1,
    }
}

pub fn from_2d(value: i32) -> Direction {
    [
        Direction::South,
        Direction::West,
        Direction::North,
        Direction::East,
    ][(value % 4).unsigned_abs() as usize]
}

pub fn step_y(direction: Direction) -> i32 {
    direction.offset()[1]
}

pub fn java_round(value: f64) -> i64 {
    let floor = value.floor();
    if value - floor >= 0.5 {
        floor as i64 + 1
    } else {
        floor as i64
    }
}
