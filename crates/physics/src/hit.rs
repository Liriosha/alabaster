use calcite_data::Direction;

use crate::vec::distance_squared;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlockHitResult {
    pub location: [f64; 3],
    pub direction: Direction,
    pub pos: [i32; 3],
    pub miss: bool,
    pub inside: bool,
    pub world_border: bool,
}

impl BlockHitResult {
    pub fn hit(
        location: [f64; 3],
        direction: Direction,
        pos: [i32; 3],
        inside: bool,
    ) -> BlockHitResult {
        BlockHitResult {
            location,
            direction,
            pos,
            miss: false,
            inside,
            world_border: false,
        }
    }

    pub fn missed(location: [f64; 3], direction: Direction, pos: [i32; 3]) -> BlockHitResult {
        BlockHitResult {
            location,
            direction,
            pos,
            miss: true,
            inside: false,
            world_border: false,
        }
    }

    pub fn with_direction(self, direction: Direction) -> BlockHitResult {
        BlockHitResult { direction, ..self }
    }

    pub fn with_position(self, pos: [i32; 3]) -> BlockHitResult {
        BlockHitResult { pos, ..self }
    }

    pub fn hit_border(self) -> BlockHitResult {
        BlockHitResult {
            world_border: true,
            ..self
        }
    }

    pub fn distance_to(&self, position: [f64; 3]) -> f64 {
        distance_squared(self.location, position)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EntityHitResult<E> {
    pub entity: E,
    pub location: [f64; 3],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HitResult<E> {
    Miss(BlockHitResult),
    Block(BlockHitResult),
    Entity(EntityHitResult<E>),
}

impl<E> HitResult<E> {
    pub fn of_block(hit: BlockHitResult) -> HitResult<E> {
        if hit.miss {
            HitResult::Miss(hit)
        } else {
            HitResult::Block(hit)
        }
    }

    pub fn location(&self) -> [f64; 3] {
        match self {
            HitResult::Miss(hit) | HitResult::Block(hit) => hit.location,
            HitResult::Entity(hit) => hit.location,
        }
    }

    pub fn distance_to(&self, position: [f64; 3]) -> f64 {
        distance_squared(self.location(), position)
    }
}
