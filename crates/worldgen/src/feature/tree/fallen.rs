use calcite_data::Direction;
use calcite_physics::SupportType;
use calcite_random::RandomSource;

use crate::feature::blocks::{above, below, relative, try_axis, valid_tree_pos};
use crate::feature::defs::{DecoratorDef, FallenTreeDef};
use crate::feature::java_set::PosSet;
use crate::feature::level::FeatureLevel;
use crate::feature::tree::decorators::Context;
use crate::feature::tree::trunk::random_horizontal;

const UPDATE_ALL: u32 = 3;
const MAX_GROUND_GAP: i32 = 2;
const GROUND_SEARCH: i32 = 6;

fn over_solid_ground<L: FeatureLevel>(region: &L, position: [i32; 3]) -> bool {
    region.face_sturdy(
        region.block(below(position)),
        position,
        Direction::Up,
        SupportType::Full,
    )
}

fn may_place_on<L: FeatureLevel>(region: &L, position: [i32; 3]) -> bool {
    valid_tree_pos(region.block(position)) && over_solid_ground(region, position)
}

fn place_log_block<L: FeatureLevel>(
    def: &FallenTreeDef,
    region: &mut L,
    random: &mut L::Random,
    position: [i32; 3],
    sideways: Option<Direction>,
) -> [i32; 3] {
    let state = def.trunk_provider.state(region, random, position);
    region.set_block(
        random,
        position,
        sideways.map_or(state, |direction| try_axis(state, direction)),
        UPDATE_ALL,
    );
    region.mark_above_for_post_processing(position);
    position
}

fn decorate<L: FeatureLevel>(
    region: &mut L,
    random: &mut L::Random,
    logs: &PosSet,
    decorators: &[DecoratorDef],
) {
    if decorators.is_empty() {
        return;
    }
    let empty = PosSet::default();
    let mut context = Context::new(region, random, logs, &empty, &empty, None);
    for decorator in decorators {
        context.decorate(decorator);
    }
}

fn can_place_entire_log<L: FeatureLevel>(
    region: &L,
    length: i32,
    start: [i32; 3],
    direction: Direction,
) -> bool {
    let mut gap = 0;
    for step in 0..length {
        let position = relative(start, direction, step);
        if !valid_tree_pos(region.block(position)) {
            return false;
        }
        if over_solid_ground(region, position) {
            gap = 0;
        } else {
            gap += 1;
            if gap > MAX_GROUND_GAP {
                return false;
            }
        }
    }
    true
}

pub fn place<L: FeatureLevel>(
    def: &FallenTreeDef,
    region: &mut L,
    random: &mut L::Random,
    origin: [i32; 3],
) -> bool {
    let mut stump = PosSet::default();
    stump.insert(place_log_block(def, region, random, origin, None));
    decorate(region, random, &stump, def.stump);
    let direction = random_horizontal(random);
    let length = def.log_length.sample(random) - 2;
    let mut start = above(relative(origin, direction, 2 + random.next_int_bounded(2)));
    for _ in 0..GROUND_SEARCH {
        if may_place_on(region, start) {
            break;
        }
        start = below(start);
    }
    if can_place_entire_log(region, length, start, direction) {
        let mut logs = PosSet::default();
        for step in 0..length {
            logs.insert(place_log_block(
                def,
                region,
                random,
                relative(start, direction, step),
                Some(direction),
            ));
        }
        decorate(region, random, &logs, def.log);
    }
    true
}
