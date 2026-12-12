use calcite_data::{Block, Direction};
use calcite_random::RandomSource;

use crate::feature::blocks::{HORIZONTAL, below, block, with};
use crate::feature::level::FeatureLevel;
use crate::feature::tree::decorators::Context;
use crate::feature::tree::trunk::random_horizontal;

fn shelf_mushroom() -> Block {
    block("minecraft:shelf_mushroom")
}

fn replaceable<L: FeatureLevel>(context: &Context<L>, position: [i32; 3]) -> bool {
    context.is_replaceable(position) && !context.is_water_or_water_nearby(position)
}

fn has_mushroom<L: FeatureLevel>(context: &Context<L>, position: [i32; 3]) -> bool {
    context.level.block(position).block() == shelf_mushroom()
}

fn has_adjacent_mushroom<L: FeatureLevel>(context: &Context<L>, position: [i32; 3]) -> bool {
    HORIZONTAL
        .iter()
        .any(|direction| has_mushroom(context, direction.relative(position)))
}

fn place_mushroom<L: FeatureLevel>(
    context: &mut Context<L>,
    position: [i32; 3],
    facing: Direction,
) {
    let age = context.random.next_int_bounded(2).to_string();
    let state = with(
        with(shelf_mushroom().default_state(), "age", &age),
        "facing",
        facing.name(),
    );
    context.set_block(position, state);
}

pub fn place<L: FeatureLevel>(context: &mut Context<L>, chance: f32) {
    if context.random.next_float() >= chance || context.logs.is_empty() {
        return;
    }
    let logs = context.logs.clone();
    let (first, last) = (logs[0], logs[logs.len() - 1]);
    if first[1] == last[1] {
        let directions = if first[0] != last[0] {
            [Direction::North, Direction::South]
        } else {
            [Direction::East, Direction::West]
        };
        for log in logs {
            for facing in directions {
                if context.random.next_float() > 0.25 {
                    continue;
                }
                let position = facing.relative(log);
                if replaceable(context, position)
                    && !has_adjacent_mushroom(context, position)
                    && !has_adjacent_mushroom(context, log)
                {
                    place_mushroom(context, position, facing);
                }
            }
        }
        return;
    }
    let first_direction = random_horizontal(context.random);
    let directions = [first_direction, first_direction.clockwise()];
    for log in logs
        .into_iter()
        .filter(|log| (1..=4).contains(&(log[1] - first[1])))
    {
        for facing in directions {
            if context.random.next_float() > 0.25 {
                continue;
            }
            let position = facing.relative(log);
            if replaceable(context, position) && !has_mushroom(context, below(position)) {
                place_mushroom(context, position, facing);
                break;
            }
        }
    }
}
