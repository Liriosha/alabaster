use std::sync::LazyLock;

use calcite_data::{Block, BlockState, Direction};

use super::{ShapeLevel, Update};
use crate::feature::blocks::{block, property, tag};
use crate::feature::level::LevelReader;

const MAX_SIZE: i32 = 21;
const MIN_WIDTH: i32 = 2;
const MIN_HEIGHT: i32 = 3;
pub const X: usize = 0;
pub const Z: usize = 2;

static PORTAL: LazyLock<Block> = LazyLock::new(|| block("minecraft:nether_portal"));

pub struct PortalShape {
    pub axis: usize,
    pub right: Direction,
    pub bottom_left: [i32; 3],
    pub portal_blocks: i32,
    pub width: i32,
    pub height: i32,
}

impl PortalShape {
    pub fn is_valid(&self) -> bool {
        (MIN_WIDTH..=MAX_SIZE).contains(&self.width)
            && (MIN_HEIGHT..=MAX_SIZE).contains(&self.height)
    }

    pub fn is_complete(&self) -> bool {
        self.is_valid() && self.portal_blocks == self.width * self.height
    }
}

pub fn portal_axis(state: BlockState) -> Option<usize> {
    match property(state, "axis")? {
        "x" => Some(X),
        "z" => Some(Z),
        _ => None,
    }
}

pub(super) fn update_shape<L: ShapeLevel + ?Sized>(
    update: &Update,
    level: &L,
    state: BlockState,
) -> Option<BlockState> {
    let axis = portal_axis(state).expect("a portal has an axis");
    let direction = update.direction;
    let wrong_axis = axis != direction.axis() && direction.is_horizontal();
    let broken = !wrong_axis
        && update.neighbor.block() != *PORTAL
        && !find_any_shape(level, update.position, axis).is_complete();
    broken.then_some(BlockState::AIR)
}

pub fn find_any_shape<L: LevelReader + ?Sized>(
    level: &L,
    pos: [i32; 3],
    axis: usize,
) -> PortalShape {
    let right = if axis == X {
        Direction::West
    } else {
        Direction::South
    };
    let empty = |bottom_left| PortalShape {
        axis,
        right,
        bottom_left,
        portal_blocks: 0,
        width: 0,
        height: 0,
    };
    let Some(bottom_left) = bottom_left(level, right, pos) else {
        return empty(pos);
    };
    let width = distance_to_edge(level, bottom_left, right);
    if !(MIN_WIDTH..=MAX_SIZE).contains(&width) {
        return empty(bottom_left);
    }
    let (rise, portal_blocks) = distance_to_top(level, bottom_left, right, width);
    let framed = (MIN_HEIGHT..=MAX_SIZE).contains(&rise)
        && has_top_frame(level, bottom_left, right, width, rise);
    PortalShape {
        axis,
        right,
        bottom_left,
        portal_blocks,
        width,
        height: if framed { rise } else { 0 },
    }
}

fn is_empty(state: BlockState) -> bool {
    state.is_air() || state.is_fire() || state.block() == *PORTAL
}

pub fn is_frame(state: BlockState) -> bool {
    tag("minecraft:nether_portal_frame").contains(state.block())
}

pub fn step(pos: [i32; 3], direction: Direction, distance: i32) -> [i32; 3] {
    let [dx, dy, dz] = direction.offset();
    [
        pos[0] + dx * distance,
        pos[1] + dy * distance,
        pos[2] + dz * distance,
    ]
}

fn bottom_left<L: LevelReader + ?Sized>(
    level: &L,
    right: Direction,
    start: [i32; 3],
) -> Option<[i32; 3]> {
    let min_y = level.min_y().max(start[1] - MAX_SIZE);
    let mut pos = start;
    while pos[1] > min_y && is_empty(level.block(Direction::Down.relative(pos))) {
        pos = Direction::Down.relative(pos);
    }
    let left = right.opposite();
    let edge = distance_to_edge(level, pos, left) - 1;
    (edge >= 0).then(|| step(pos, left, edge))
}

fn distance_to_edge<L: LevelReader + ?Sized>(
    level: &L,
    pos: [i32; 3],
    direction: Direction,
) -> i32 {
    for width in 0..=MAX_SIZE {
        let at = step(pos, direction, width);
        let state = level.block(at);
        if !is_empty(state) {
            return if is_frame(state) { width } else { 0 };
        }
        if !is_frame(level.block(Direction::Down.relative(at))) {
            return 0;
        }
    }
    0
}

fn distance_to_top<L: LevelReader + ?Sized>(
    level: &L,
    bottom_left: [i32; 3],
    right: Direction,
    width: i32,
) -> (i32, i32) {
    let mut portal_blocks = 0;
    for rise in 0..MAX_SIZE {
        let row = step(bottom_left, Direction::Up, rise);
        if !is_frame(level.block(step(row, right, -1)))
            || !is_frame(level.block(step(row, right, width)))
        {
            return (rise, portal_blocks);
        }
        for across in 0..width {
            let state = level.block(step(row, right, across));
            if !is_empty(state) {
                return (rise, portal_blocks);
            }
            if state.block() == *PORTAL {
                portal_blocks += 1;
            }
        }
    }
    (MAX_SIZE, portal_blocks)
}

fn has_top_frame<L: LevelReader + ?Sized>(
    level: &L,
    bottom_left: [i32; 3],
    right: Direction,
    width: i32,
    rise: i32,
) -> bool {
    let top = step(bottom_left, Direction::Up, rise);
    (0..width).all(|across| is_frame(level.block(step(top, right, across))))
}
