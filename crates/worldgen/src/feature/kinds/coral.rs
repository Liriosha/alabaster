use calcite_data::Direction;
use calcite_random::RandomSource;

use crate::feature::blocks::{HORIZONTAL, shuffle};
use crate::feature::defs::PlacedId;
use crate::feature::level::FeatureLevel;
use crate::feature::placement::place as place_placed;

pub fn tree<L: FeatureLevel>(
    placed: PlacedId,
    region: &mut L,
    random: &mut L::Random,
    origin: [i32; 3],
) -> bool {
    let mut position = origin;
    let trunk = random.next_int_bounded(3) + 1;
    for _ in 0..trunk {
        if !place_placed(region, random, placed, position, None) {
            return true;
        }
        position = Direction::Up.relative(position);
    }
    let top = position;
    let branches = random.next_int_bounded(3) + 2;
    let mut directions = HORIZONTAL;
    shuffle(&mut directions, random);
    for &branch in directions.iter().take(branches as usize) {
        position = branch.relative(top);
        let height = random.next_int_bounded(5) + 2;
        let mut segment = 0;
        let mut index = 0;
        while index < height && place_placed(region, random, placed, position, None) {
            segment += 1;
            position = Direction::Up.relative(position);
            if index == 0 || segment >= 2 && random.next_float() < 0.25 {
                position = branch.relative(position);
                segment = 0;
            }
            index += 1;
        }
    }
    true
}

pub fn claw<L: FeatureLevel>(
    placed: PlacedId,
    region: &mut L,
    random: &mut L::Random,
    origin: [i32; 3],
) -> bool {
    if !place_placed(region, random, placed, origin, None) {
        return false;
    }
    let claw = HORIZONTAL[random.next_int_bounded(4) as usize];
    let branches = random.next_int_bounded(2) + 2;
    let mut directions = [claw, claw.clockwise(), claw.counter_clockwise()];
    shuffle(&mut directions, random);
    for &branch in directions.iter().take(branches as usize) {
        let mut position = branch.relative(origin);
        let sideways = random.next_int_bounded(2) + 1;
        let (segment, inward) = if branch == claw {
            (claw, random.next_int_bounded(3) + 2)
        } else {
            position = Direction::Up.relative(position);
            let segment = [branch, Direction::Up][random.next_int_bounded(2) as usize];
            (segment, random.next_int_bounded(3) + 3)
        };
        let mut index = 0;
        while index < sideways && place_placed(region, random, placed, position, None) {
            position = segment.relative(position);
            index += 1;
        }
        position = Direction::Up.relative(segment.opposite().relative(position));
        for _ in 0..inward {
            position = claw.relative(position);
            if !place_placed(region, random, placed, position, None) {
                break;
            }
            if random.next_float() < 0.25 {
                position = Direction::Up.relative(position);
            }
        }
    }
    true
}
