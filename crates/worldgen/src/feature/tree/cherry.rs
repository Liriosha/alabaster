use calcite_data::Direction;
use calcite_random::RandomSource;

use crate::feature::blocks::{dist_manhattan, offset, relative};
use crate::feature::defs::TrunkKind;
use crate::feature::level::FeatureLevel;
use crate::feature::tree::Grower;
use crate::feature::tree::trunk::{Attachment, random_horizontal};

fn uniform(random: &mut impl RandomSource, min: i32, max: i32) -> i32 {
    random.next_int_bounded(max - min + 1) + min
}

pub fn place<L: FeatureLevel>(
    tree: &mut Grower<L>,
    height: i32,
    origin: [i32; 3],
) -> Vec<Attachment> {
    let TrunkKind::Cherry {
        branch_count,
        start_offset: [start_min, start_max],
        ..
    } = &tree.def.trunk.kind
    else {
        unreachable!("only cherry trunks grow cherry branches")
    };
    tree.place_below_trunk(offset(origin, 0, -1, 0));
    let first = 0.max(height - 1 + uniform(tree.random, *start_min, *start_max));
    let mut second = 0.max(height - 1 + uniform(tree.random, *start_min, start_max - 1));
    if second >= first {
        second += 1;
    }
    let count = branch_count.sample(tree.random);
    let middle = count == 3;
    let both = count >= 2;
    let trunk_height = if middle {
        height
    } else if both {
        first.max(second) + 1
    } else {
        first + 1
    };
    for y in 0..trunk_height {
        tree.place_log(offset(origin, 0, y, 0), None);
    }
    let mut attachments = Vec::new();
    if middle {
        attachments.push(Attachment::new(
            offset(origin, 0, trunk_height, 0),
            0,
            false,
        ));
    }
    let direction = random_horizontal(tree.random);
    attachments.push(branch(
        tree,
        height,
        origin,
        direction,
        direction,
        first,
        first < trunk_height - 1,
    ));
    if both {
        attachments.push(branch(
            tree,
            height,
            origin,
            direction,
            direction.opposite(),
            second,
            second < trunk_height - 1,
        ));
    }
    attachments
}

fn branch<L: FeatureLevel>(
    tree: &mut Grower<L>,
    height: i32,
    origin: [i32; 3],
    sideways: Direction,
    direction: Direction,
    start: i32,
    continues_up: bool,
) -> Attachment {
    let TrunkKind::Cherry {
        horizontal_length,
        end_offset,
        ..
    } = &tree.def.trunk.kind
    else {
        unreachable!("only cherry trunks grow cherry branches")
    };
    let mut position = offset(origin, 0, start, 0);
    let end_y = height - 1 + end_offset.sample(tree.random);
    let away = continues_up || end_y < start;
    let distance = horizontal_length.sample(tree.random) + i32::from(away);
    let end = offset(relative(origin, direction, distance), 0, end_y, 0);
    for _ in 0..if away { 2 } else { 1 } {
        position = direction.relative(position);
        tree.place_log(position, Some(sideways));
    }
    let vertical = if end[1] > position[1] {
        Direction::Up
    } else {
        Direction::Down
    };
    loop {
        let remaining = dist_manhattan(position, end);
        if remaining == 0 {
            return Attachment::new(offset(end, 0, 1, 0), 0, false);
        }
        let chance = (end[1] - position[1]).abs() as f32 / remaining as f32;
        let grow_vertically = tree.random.next_float() < chance;
        position = if grow_vertically { vertical } else { direction }.relative(position);
        tree.place_log(
            position,
            if grow_vertically {
                None
            } else {
                Some(sideways)
            },
        );
    }
}
