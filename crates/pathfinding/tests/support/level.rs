use calcite_data::{Block, BlockState};
use calcite_pathfinding::{PathTypeCache, PathWorld};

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

pub struct Level {
    pub layout: Layout,
    pub cache: PathTypeCache,
}

impl Level {
    pub fn new(min_y: i32, height: i32, sea_level: i32) -> Level {
        Level {
            layout: Layout {
                min_y,
                height,
                sea_level,
                grid: vec![BlockState::AIR; GRID * GRID * GRID],
            },
            cache: PathTypeCache::default(),
        }
    }
}

const GRID: usize = 128;
const HALF: i32 = GRID as i32 / 2;

pub struct Layout {
    pub min_y: i32,
    pub height: i32,
    pub sea_level: i32,
    grid: Vec<BlockState>,
}

impl Layout {
    fn index(x: i32, y: i32, z: i32) -> Option<usize> {
        let cell = [x + HALF, y + HALF, z + HALF];
        if cell.iter().any(|&value| value < 0 || value >= GRID as i32) {
            return None;
        }
        let [x, y, z] = cell.map(|value| value as usize);
        let sections = GRID >> 4;
        let section = ((y >> 4) * sections + (z >> 4)) * sections + (x >> 4);
        Some(section << 12 | (y & 15) << 8 | (z & 15) << 4 | (x & 15))
    }

    pub fn put(&mut self, x: i32, y: i32, z: i32, state: BlockState) {
        let index = Layout::index(x, y, z).expect("a layout block is inside the grid");
        self.grid[index] = state;
    }

    pub fn can_see_sky(&self, x: i32, y: i32, z: i32) -> bool {
        (y..HALF).all(|above| self.layout(x, above, z).is_air())
    }

    pub fn layout(&self, x: i32, y: i32, z: i32) -> BlockState {
        if y < self.min_y || y >= self.min_y + self.height {
            return BlockState::AIR;
        }
        Layout::index(x, y, z).map_or(BlockState::AIR, |index| self.grid[index])
    }
}

pub struct Region<'a> {
    level: &'a Layout,
    min_chunk: [i32; 2],
    max_chunk: [i32; 2],
}

impl<'a> Region<'a> {
    pub fn around(level: &'a Layout, center: [i32; 3], radius: i32) -> Region<'a> {
        Region::between(
            level,
            center.map(|value| value - radius),
            center.map(|value| value + radius),
        )
    }

    pub fn between(level: &'a Layout, from: [i32; 3], to: [i32; 3]) -> Region<'a> {
        Region {
            level,
            min_chunk: [from[0] >> 4, from[2] >> 4],
            max_chunk: [to[0] >> 4, to[2] >> 4],
        }
    }
}

impl PathWorld for Region<'_> {
    fn block_state(&self, x: i32, y: i32, z: i32) -> BlockState {
        let (chunk_x, chunk_z) = (x >> 4, z >> 4);
        if chunk_x < self.min_chunk[0]
            || chunk_x > self.max_chunk[0]
            || chunk_z < self.min_chunk[1]
            || chunk_z > self.max_chunk[1]
        {
            return BlockState::AIR;
        }
        self.level.layout(x, y, z)
    }

    fn min_y(&self) -> i32 {
        self.level.min_y
    }

    fn sea_level(&self) -> i32 {
        self.level.sea_level
    }
}
