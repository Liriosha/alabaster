use std::collections::HashMap;
use std::collections::VecDeque;

use calcite_data::{BlockState, Direction};

use super::super::Level;
use super::super::blocks::{Pos, UPDATE_ALL};
use super::super::interaction::{facing, has_tag, is_true, value, with};

const PART: &str = "side_chain";
const UNCONNECTED: &str = "unconnected";
const LEFT: &str = "left";
const RIGHT: &str = "right";
const CENTER: &str = "center";
const MAX_CHAIN: usize = 3;
const WOODEN_SHELVES: &str = "minecraft:wooden_shelves";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    Unconnected,
    Right,
    Center,
    Left,
}

impl Part {
    fn of(state: BlockState) -> Part {
        match value(state, PART) {
            Some(RIGHT) => Part::Right,
            Some(CENTER) => Part::Center,
            Some(LEFT) => Part::Left,
            _ => Part::Unconnected,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Part::Unconnected => UNCONNECTED,
            Part::Right => RIGHT,
            Part::Center => CENTER,
            Part::Left => LEFT,
        }
    }

    fn connected(self) -> bool {
        self != Part::Unconnected
    }

    fn towards(self, end: Part) -> bool {
        self == Part::Center || self == end
    }

    fn chain_end(self) -> bool {
        self != Part::Center
    }

    fn joined_right(self) -> Part {
        if matches!(self, Part::Unconnected | Part::Left) {
            Part::Left
        } else {
            Part::Center
        }
    }

    fn joined_left(self) -> Part {
        if matches!(self, Part::Unconnected | Part::Right) {
            Part::Right
        } else {
            Part::Center
        }
    }

    fn left_right(self) -> Part {
        if matches!(self, Part::Unconnected | Part::Left) {
            Part::Unconnected
        } else {
            Part::Right
        }
    }

    fn left_left(self) -> Part {
        if matches!(self, Part::Unconnected | Part::Right) {
            Part::Unconnected
        } else {
            Part::Left
        }
    }
}

pub(super) fn connectable(state: BlockState) -> bool {
    has_tag(state, WOODEN_SHELVES) && is_true(state, "powered")
}

#[derive(Clone, Copy)]
struct Neighbor {
    pos: Pos,
    part: Option<Part>,
}

impl Neighbor {
    fn chain_end(self) -> bool {
        self.part.is_none_or(Part::chain_end)
    }

    fn towards(self, end: Part) -> bool {
        self.part.is_some_and(|part| part.towards(end))
    }
}

struct Neighbors {
    facing: Direction,
    center: Pos,
    cache: HashMap<Pos, Neighbor>,
}

impl Neighbors {
    fn new(facing: Direction, center: Pos) -> Neighbors {
        Neighbors {
            facing,
            center,
            cache: HashMap::new(),
        }
    }

    fn at(&mut self, level: &Level, direction: Direction, steps: i32) -> Neighbor {
        let step = direction.offset();
        let pos = [0, 1, 2].map(|axis| self.center[axis] + step[axis] * steps);
        let direction = self.facing;
        *self.cache.entry(pos).or_insert_with(|| {
            let state = level.block(pos);
            let joins = connectable(state) && facing(state) == Some(direction);
            Neighbor {
                pos,
                part: joins.then(|| Part::of(state)),
            }
        })
    }

    fn left(&mut self, level: &Level, steps: i32) -> Neighbor {
        self.at(level, self.facing.clockwise(), steps)
    }

    fn right(&mut self, level: &Level, steps: i32) -> Neighbor {
        self.at(level, self.facing.counter_clockwise(), steps)
    }
}

fn set_part(level: &mut Level, pos: Pos, part: Part) {
    let state = level.block(pos);
    if Part::of(state) != part {
        level.set_block(pos, with(state, PART, part.name()), UPDATE_ALL);
    }
}

fn change(level: &mut Level, neighbor: Neighbor, changed: fn(Part) -> Part) {
    if let Some(part) = neighbor.part {
        set_part(level, neighbor.pos, changed(part));
    }
}

pub(super) fn connected_to(level: &Level, pos: Pos) -> Vec<Pos> {
    let state = level.block(pos);
    let Some(facing) = facing(state).filter(|_| connectable(state)) else {
        return Vec::new();
    };
    let mut neighbors = Neighbors::new(facing, pos);
    let mut chain = VecDeque::from([pos]);
    for steps in 1..MAX_CHAIN as i32 {
        let neighbor = neighbors.left(level, steps);
        if neighbor.towards(Part::Left) {
            chain.push_front(neighbor.pos);
        }
        if neighbor.chain_end() {
            break;
        }
    }
    for steps in 1..MAX_CHAIN as i32 {
        let neighbor = neighbors.right(level, steps);
        if neighbor.towards(Part::Right) {
            chain.push_back(neighbor.pos);
        }
        if neighbor.chain_end() {
            break;
        }
    }
    chain.into()
}

pub(super) fn power_down(level: &mut Level, pos: Pos, state: BlockState) {
    let Some(facing) = facing(state) else {
        return;
    };
    let mut neighbors = Neighbors::new(facing, pos);
    let left = neighbors.left(level, 1);
    let right = neighbors.right(level, 1);
    change(level, left, Part::left_right);
    change(level, right, Part::left_left);
}

fn chain_length(level: &Level, neighbor: Neighbor) -> usize {
    if neighbor.part.is_some() {
        connected_to(level, neighbor.pos).len()
    } else {
        0
    }
}

fn can_connect(joining: usize, length: usize) -> bool {
    joining > 0 && length + joining <= MAX_CHAIN
}

pub(super) fn power_up(level: &mut Level, pos: Pos, state: BlockState, old: BlockState) {
    let Some(facing) = facing(state).filter(|_| connectable(state)) else {
        return;
    };
    let reconnecting = connectable(old) && Part::of(old).connected();
    if Part::of(state).connected() || reconnecting {
        return;
    }
    let mut neighbors = Neighbors::new(facing, pos);
    let left = neighbors.left(level, 1);
    let right = neighbors.right(level, 1);
    let (on_left, on_right) = (chain_length(level, left), chain_length(level, right));
    let mut own = Part::Unconnected;
    let mut length = 1;
    if can_connect(on_left, length) {
        own = own.joined_left();
        change(level, left, Part::joined_right);
        length += on_left;
    }
    if can_connect(on_right, length) {
        own = own.joined_right();
        change(level, right, Part::joined_left);
    }
    set_part(level, pos, own);
}
