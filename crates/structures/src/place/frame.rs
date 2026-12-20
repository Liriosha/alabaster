use calcite_data::Direction;

use crate::geometry::{BoundingBox, Mirror, Rotation};

#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub bb: BoundingBox,
    pub orientation: Option<Direction>,
    pub rotation: Rotation,
    pub mirror: Mirror,
}

impl Frame {
    pub fn new(bb: BoundingBox, orientation: Option<Direction>) -> Frame {
        let turned = matches!(orientation, Some(Direction::West | Direction::East));
        let flipped = matches!(orientation, Some(Direction::South | Direction::West));
        Frame {
            bb,
            orientation,
            rotation: if turned {
                Rotation::Clockwise90
            } else {
                Rotation::None
            },
            mirror: if flipped {
                Mirror::LeftRight
            } else {
                Mirror::None
            },
        }
    }

    pub fn world_pos(&self, x: i32, y: i32, z: i32) -> [i32; 3] {
        let bb = &self.bb;
        let Some(facing) = self.orientation else {
            return [x, y, z];
        };
        let y = bb.min_y + y;
        match facing {
            Direction::North => [bb.min_x + x, y, bb.max_z - z],
            Direction::South => [bb.min_x + x, y, bb.min_z + z],
            Direction::West => [bb.max_x - z, y, bb.min_z + x],
            Direction::East => [bb.min_x + z, y, bb.min_z + x],
            _ => [x, y, z],
        }
    }

    pub fn world_x(&self, x: i32, z: i32) -> i32 {
        self.world_pos(x, 0, z)[0]
    }

    pub fn world_y(&self, y: i32) -> i32 {
        self.world_pos(0, y, 0)[1]
    }

    pub fn world_z(&self, x: i32, z: i32) -> i32 {
        self.world_pos(x, 0, z)[2]
    }
}
