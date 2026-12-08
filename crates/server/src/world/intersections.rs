use std::cell::RefCell;

use super::Level;
use super::blocks::Pos;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockIntersection {
    InBlock,
    InFluid,
    InAir,
}

impl BlockIntersection {
    pub fn id(self) -> i32 {
        match self {
            BlockIntersection::InBlock => 0,
            BlockIntersection::InFluid => 1,
            BlockIntersection::InAir => 2,
        }
    }
}

#[derive(Default)]
pub struct Intersections(RefCell<Option<Vec<(Pos, BlockIntersection)>>>);

impl Level {
    pub fn watch_block_intersections(&self, watched: bool) {
        let mut noted = self.intersections.0.borrow_mut();
        if watched != noted.is_some() {
            *noted = watched.then(Vec::new);
        }
    }

    pub fn watches_block_intersections(&self) -> bool {
        self.intersections.0.borrow().is_some()
    }

    pub fn note_block_intersection(&self, pos: Pos, kind: BlockIntersection) {
        if let Some(noted) = self.intersections.0.borrow_mut().as_mut() {
            noted.push((pos, kind));
        }
    }

    pub fn take_block_intersections(&self) -> Vec<(Pos, BlockIntersection)> {
        self.intersections
            .0
            .borrow_mut()
            .as_mut()
            .map(std::mem::take)
            .unwrap_or_default()
    }
}
