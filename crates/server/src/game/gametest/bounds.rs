use calcite_physics::Aabb;

use super::registry::{ROTATIONS, test_instance};
use crate::world::block_entities::TestInstance;
use crate::world::blocks::Pos;

const STRUCTURE_OFFSET: Pos = [0, 1, 1];

pub struct BlockBox {
    pub min: Pos,
    pub max: Pos,
}

impl BlockBox {
    pub fn from_corners(first: Pos, second: Pos) -> BlockBox {
        BlockBox {
            min: std::array::from_fn(|axis| first[axis].min(second[axis])),
            max: std::array::from_fn(|axis| first[axis].max(second[axis])),
        }
    }

    pub fn inflated(&self, by: i32) -> BlockBox {
        BlockBox {
            min: self.min.map(|value| value - by),
            max: self.max.map(|value| value + by),
        }
    }

    pub fn contains(&self, pos: Pos) -> bool {
        (0..3).all(|axis| (self.min[axis]..=self.max[axis]).contains(&pos[axis]))
    }

    pub fn aabb(&self) -> Aabb {
        Aabb::new(
            self.min.map(f64::from),
            self.max.map(|value| f64::from(value + 1)),
        )
    }

    pub fn positions(&self) -> Vec<Pos> {
        let mut positions = Vec::new();
        for z in self.min[2]..=self.max[2] {
            for y in self.min[1]..=self.max[1] {
                for x in self.min[0]..=self.max[0] {
                    positions.push([x, y, z]);
                }
            }
        }
        positions
    }
}

pub struct TestBox {
    pub block: Pos,
    pub size: [i32; 3],
    pub rotation: usize,
    pub padding: i32,
    pub sky_access: bool,
}

impl TestBox {
    pub fn of(block: Pos, test: &TestInstance) -> TestBox {
        let definition = test.data.test.as_deref().and_then(test_instance);
        let own = ROTATIONS
            .iter()
            .position(|name| *name == test.data.rotation)
            .unwrap_or(0);
        TestBox {
            block,
            size: test.data.size,
            rotation: (definition.as_ref().map_or(0, |test| test.rotation) + own) % ROTATIONS.len(),
            padding: definition.as_ref().map_or(0, |test| test.padding),
            sky_access: definition.as_ref().is_some_and(|test| test.sky_access),
        }
    }

    pub fn structure_pos(&self) -> Pos {
        std::array::from_fn(|axis| self.block[axis] + self.padding + STRUCTURE_OFFSET[axis])
    }

    fn transformed_size(&self) -> [i32; 3] {
        let [x, y, z] = self.size;
        if self.rotation % 2 == 1 {
            [z, y, x]
        } else {
            [x, y, z]
        }
    }

    pub fn structure_box(&self) -> BlockBox {
        let low = self.structure_pos();
        let size = self.transformed_size();
        BlockBox::from_corners(low, std::array::from_fn(|axis| low[axis] + size[axis] - 1))
    }

    pub fn test_box(&self) -> BlockBox {
        self.structure_box().inflated(self.padding)
    }

    pub fn boundary(&self) -> Vec<Pos> {
        let bounds = self.structure_box();
        let low = bounds.min.map(|value| value - 1);
        let high = bounds.max.map(|value| value + 1);
        BlockBox {
            min: low,
            max: high,
        }
        .positions()
        .into_iter()
        .filter(|&[x, y, z]| {
            let side = x == low[0] || x == high[0] || z == low[2] || z == high[2] || y == low[1];
            side || (y == high[1] && !self.sky_access)
        })
        .collect()
    }
}

pub fn new_test_box(block: Pos, size: [i32; 3]) -> BlockBox {
    let low = std::array::from_fn(|axis| block[axis] + STRUCTURE_OFFSET[axis]);
    BlockBox::from_corners(low, std::array::from_fn(|axis| low[axis] + size[axis] - 1))
}
