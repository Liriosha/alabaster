use std::collections::{HashMap, HashSet};

use calcite_data::{Block, BlockState, Direction};
use calcite_physics::{BlockEntityShape, BlockGetter, CollisionGetter};

const MIN_Y: i32 = -64;
const MAX_Y: i32 = 320;

pub fn parse_state(text: &str) -> BlockState {
    let (name, properties) = match text.split_once('[') {
        Some((name, rest)) => (
            name,
            rest.strip_suffix(']').expect("block properties end with ]"),
        ),
        None => (text, ""),
    };
    let block = Block::from_name(name).unwrap_or_else(|| panic!("unknown block {name}"));
    let mut state = block.default_state();
    for pair in properties.split(',').filter(|pair| !pair.is_empty()) {
        let (key, value) = pair.split_once('=').expect("a block property is key=value");
        state = state
            .with_named(key, value)
            .unwrap_or_else(|| panic!("{name} has no {key}={value}"));
    }
    state
}

pub fn direction(name: &str) -> Direction {
    match name {
        "down" => Direction::Down,
        "up" => Direction::Up,
        "north" => Direction::North,
        "south" => Direction::South,
        "west" => Direction::West,
        "east" => Direction::East,
        _ => panic!("unknown direction {name}"),
    }
}

pub fn direction_name(direction: Direction) -> &'static str {
    match direction {
        Direction::Down => "down",
        Direction::Up => "up",
        Direction::North => "north",
        Direction::South => "south",
        Direction::West => "west",
        Direction::East => "east",
    }
}

const GRID: i32 = 96;
const HALF: i32 = GRID / 2;

pub struct Layout {
    grid: Vec<BlockState>,
    far: HashMap<[i32; 3], BlockState>,
    pub entities: HashMap<[i32; 3], BlockEntityShape>,
    pub unloaded: HashSet<(i32, i32)>,
    pub no_clip: Option<Direction>,
}

impl Default for Layout {
    fn default() -> Layout {
        Layout {
            grid: vec![BlockState::AIR; (GRID * GRID * GRID) as usize],
            far: HashMap::new(),
            entities: HashMap::new(),
            unloaded: HashSet::new(),
            no_clip: None,
        }
    }
}

fn index([x, y, z]: [i32; 3]) -> Option<usize> {
    let local = [x + HALF, y + HALF, z + HALF];
    local
        .iter()
        .all(|value| (0..GRID).contains(value))
        .then(|| ((local[1] * GRID + local[2]) * GRID + local[0]) as usize)
}

impl Layout {
    pub fn get(&self, pos: [i32; 3]) -> BlockState {
        match index(pos) {
            Some(index) => self.grid[index],
            None => self.far.get(&pos).copied().unwrap_or(BlockState::AIR),
        }
    }

    pub fn set(&mut self, pos: [i32; 3], state: BlockState) {
        match index(pos) {
            Some(index) => self.grid[index] = state,
            None => {
                self.far.insert(pos, state);
            }
        }
    }
}

#[derive(Clone, Copy)]
pub struct View<'a>(pub &'a Layout);

impl BlockGetter for View<'_> {
    fn block_state(&self, pos: [i32; 3]) -> BlockState {
        if pos[1] < MIN_Y || pos[1] >= MAX_Y {
            return Block::from_name("minecraft:void_air")
                .expect("void air exists")
                .default_state();
        }
        self.0.get(pos)
    }

    fn block_entity_shape(&self, pos: [i32; 3]) -> Option<BlockEntityShape> {
        match self.0.entities.get(&pos).copied()? {
            BlockEntityShape::MovingPiston(mut piston) => {
                piston.no_clip = self.0.no_clip;
                Some(BlockEntityShape::MovingPiston(piston))
            }
            other => Some(other),
        }
    }
}

impl CollisionGetter for View<'_> {
    type Chunk = Self;

    fn chunk_for_collisions(&self, chunk_x: i32, chunk_z: i32) -> Option<Self> {
        (!self.0.unloaded.contains(&(chunk_x, chunk_z))).then_some(*self)
    }
}
