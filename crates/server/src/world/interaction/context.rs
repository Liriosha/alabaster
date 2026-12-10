use calcite_data::{Block, Direction};
use calcite_items::ItemStack;
use calcite_java::mth::{DEG_TO_RAD, cos, floor, sin};
use calcite_protocol::play::BlockHit;

use super::super::Level;
use super::super::blocks::Pos;
use super::{NotPorted, can_be_replaced};

const HORIZONTAL_BY_DATA: [Direction; 4] = [
    Direction::South,
    Direction::West,
    Direction::North,
    Direction::East,
];
const QUARTER_TURN: f32 = 90.0;
const DIRECTIONAL_CURSOR: [f32; 3] = [0.5, 0.0, 0.5];

#[derive(Clone, Copy)]
pub struct Looking {
    pub yaw: f32,
    pub head_yaw: f32,
    pub pitch: f32,
}

impl Looking {
    pub fn direction(&self) -> Direction {
        HORIZONTAL_BY_DATA[(floor(f64::from(self.yaw) / 90.0 + 0.5) & 3) as usize]
    }

    pub fn ordered_by_nearest(&self) -> [Direction; 6] {
        let pitch = self.pitch * DEG_TO_RAD;
        let yaw = -self.head_yaw * DEG_TO_RAD;
        let (pitch_sin, pitch_cos) = (sin(f64::from(pitch)), cos(f64::from(pitch)));
        let (yaw_sin, yaw_cos) = (sin(f64::from(yaw)), cos(f64::from(yaw)));
        let (x_pos, y_pos, z_pos) = (yaw_sin > 0.0, pitch_sin < 0.0, yaw_cos > 0.0);
        let x_yaw = if x_pos { yaw_sin } else { -yaw_sin };
        let y_mag = if y_pos { -pitch_sin } else { pitch_sin };
        let z_yaw = if z_pos { yaw_cos } else { -yaw_cos };
        let x_mag = x_yaw * pitch_cos;
        let z_mag = z_yaw * pitch_cos;
        let axis_x = if x_pos {
            Direction::East
        } else {
            Direction::West
        };
        let axis_y = if y_pos {
            Direction::Up
        } else {
            Direction::Down
        };
        let axis_z = if z_pos {
            Direction::South
        } else {
            Direction::North
        };
        if x_yaw > z_yaw {
            if y_mag > x_mag {
                ordered(axis_y, axis_x, axis_z)
            } else if z_mag > y_mag {
                ordered(axis_x, axis_z, axis_y)
            } else {
                ordered(axis_x, axis_y, axis_z)
            }
        } else if y_mag > z_mag {
            ordered(axis_y, axis_z, axis_x)
        } else if x_mag > y_mag {
            ordered(axis_z, axis_x, axis_y)
        } else {
            ordered(axis_z, axis_y, axis_x)
        }
    }
}

fn ordered(first: Direction, second: Direction, third: Direction) -> [Direction; 6] {
    [
        first,
        second,
        third,
        third.opposite(),
        second.opposite(),
        first.opposite(),
    ]
}

pub struct PlaceContext {
    pub hit: BlockHit,
    pub stack: ItemStack,
    pub looking: Looking,
    pub secondary: bool,
    pub game_master: bool,
    pub age: Option<i32>,
    replace_clicked: bool,
}

impl PlaceContext {
    pub fn directional(
        pos: Pos,
        facing: Direction,
        stack: &ItemStack,
        clicked: Direction,
    ) -> PlaceContext {
        let horizontal = if facing.is_horizontal() {
            facing
        } else {
            Direction::North
        };
        let index = HORIZONTAL_BY_DATA
            .iter()
            .position(|direction| *direction == horizontal)
            .unwrap_or(0);
        let yaw = index as f32 * QUARTER_TURN;
        PlaceContext {
            hit: BlockHit {
                pos,
                direction: clicked,
                cursor: DIRECTIONAL_CURSOR,
                inside: false,
                world_border: false,
            },
            stack: stack.clone(),
            looking: Looking {
                yaw,
                head_yaw: yaw,
                pitch: 0.0,
            },
            secondary: false,
            game_master: false,
            age: None,
            replace_clicked: true,
        }
    }

    pub fn new(
        level: &Level,
        hit: BlockHit,
        stack: &ItemStack,
        looking: Looking,
        secondary: bool,
    ) -> Result<PlaceContext, NotPorted> {
        let mut context = PlaceContext {
            hit,
            stack: stack.clone(),
            looking,
            secondary,
            game_master: false,
            age: None,
            replace_clicked: true,
        };
        context.replace_clicked = can_be_replaced(level, level.block(hit.pos), &context)?;
        Ok(context)
    }

    pub fn at(
        &self,
        level: &Level,
        pos: Pos,
        direction: Direction,
    ) -> Result<PlaceContext, NotPorted> {
        let step = direction.offset();
        let cursor = [0, 1, 2].map(|axis| 0.5 + step[axis] as f32 * 0.5);
        let hit = BlockHit {
            pos,
            direction,
            cursor,
            inside: false,
            world_border: false,
        };
        let mut context = PlaceContext::new(level, hit, &self.stack, self.looking, self.secondary)?;
        context.game_master = self.game_master;
        Ok(context)
    }

    pub fn inside(&self) -> bool {
        self.hit.inside
    }

    pub fn replacing_clicked(&self) -> bool {
        self.replace_clicked
    }

    pub fn pos(&self) -> Pos {
        if self.replace_clicked {
            self.hit.pos
        } else {
            self.hit.direction.relative(self.hit.pos)
        }
    }

    pub fn face(&self) -> Direction {
        self.hit.direction
    }

    pub fn location(&self) -> [f64; 3] {
        self.hit.location()
    }

    pub fn can_place(&self, level: &Level) -> Result<bool, NotPorted> {
        if self.replace_clicked {
            return Ok(true);
        }
        can_be_replaced(level, level.block(self.pos()), self)
    }

    pub fn holds(&self, block: Block) -> bool {
        self.stack.item == block.item()
    }

    pub fn item_empty(&self) -> bool {
        self.stack.is_empty()
    }

    pub fn nearest_looking_direction(&self) -> Direction {
        self.looking.ordered_by_nearest()[0]
    }

    pub fn horizontal_direction(&self) -> Direction {
        self.looking.direction()
    }

    pub fn clicked_above_half(&self) -> bool {
        self.location()[1] - f64::from(self.pos()[1]) > 0.5
    }

    pub fn nearest_looking_directions(&self) -> [Direction; 6] {
        let mut directions = self.looking.ordered_by_nearest();
        if self.replace_clicked {
            return directions;
        }
        let opposite = self.face().opposite();
        if let Some(index) = directions
            .iter()
            .position(|direction| *direction == opposite)
            && index > 0
        {
            directions[..=index].rotate_right(1);
        }
        directions
    }
}
