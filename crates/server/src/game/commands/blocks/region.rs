use calcite_nbt::Tag;

use super::super::message::{CommandError, failure};
use crate::world::blocks::Pos;

#[derive(Clone, Copy)]
pub struct Region {
    pub min: Pos,
    pub max: Pos,
}

impl Region {
    pub fn from_corners(a: Pos, b: Pos) -> Region {
        Region {
            min: [0, 1, 2].map(|axis| a[axis].min(b[axis])),
            max: [0, 1, 2].map(|axis| a[axis].max(b[axis])),
        }
    }

    pub fn length(&self) -> Pos {
        [0, 1, 2].map(|axis| self.max[axis].wrapping_sub(self.min[axis]))
    }

    pub fn area(&self) -> i64 {
        self.length()
            .iter()
            .map(|&length| i64::from(length) + 1)
            .product()
    }

    pub fn intersects(&self, other: &Region) -> bool {
        (0..3).all(|axis| self.max[axis] >= other.min[axis] && self.min[axis] <= other.max[axis])
    }

    pub fn on_edge(&self, pos: Pos) -> bool {
        (0..3).any(|axis| pos[axis] == self.min[axis] || pos[axis] == self.max[axis])
    }

    pub fn positions(self) -> impl Iterator<Item = Pos> {
        let Region { min, max } = self;
        (min[2]..=max[2]).flat_map(move |z| {
            (min[1]..=max[1]).flat_map(move |y| (min[0]..=max[0]).map(move |x| [x, y, z]))
        })
    }
}

pub fn offset(pos: Pos, by: Pos) -> Pos {
    [0, 1, 2].map(|axis| pos[axis].wrapping_add(by[axis]))
}

pub fn region_too_large(key: &'static str, limit: i32, area: i64) -> CommandError {
    failure(key, vec![Tag::Int(limit), Tag::Long(area)])
}
